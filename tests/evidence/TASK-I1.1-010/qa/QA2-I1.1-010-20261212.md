# QA2-I1.1-010 — 独立 QA 验证报告（G-AUTO / G-INT，Round 2）

| 属性 | 值 |
|---|---|
| 报告 ID | QA2-I1.1-010-20261212 |
| 任务 | TASK-I1.1-010 — 统一日志、Correlation ID 与诊断元信息 |
| PR / Head SHA | #88 / `7b77d065072bee130e697e4e49b378cf4a2db9e2` |
| Worktree | `/Users/xuesh/www/Maestro-worktrees/TASK-I1.1-010` |
| 验证角色 | 独立 QA Verifier（G-AUTO + G-INT；非 Implementer，未修改源码/未 commit/未 merge） |
| 日期 | 2026-12-12 |
| 环境 | macOS Darwin；cargo/rustc `1.98.1`；node `v22.23.4`；pnpm `12.5.1`；Python `3.13.12`；jsonschema `4.26.0` |

## 0. 验证前置与约定

- `git rev-parse HEAD` = `7b77d065072bee130e697e4e49b378cf4a2db9e2`，与 PR #88 Head 一致；验证前后 tracked 工作树均为 clean。
- **本轮为 Round 2。此前 `QA-I1.1-010-20261212.md`（Head `008ca114…`）在本 Head 无效，不引用其结论。**
- 仓库根无 `Cargo.toml`；workspace cargo 命令按 `.github/workflows/ci.yml:74-82` 的 `working-directory: src-tauri` 执行。desktop 测试在 worktree 根用 `--manifest-path` 执行。
- 前置构建产物 `src/node_modules/`、`src/dist/web/`、`src-tauri/target/` 已存在（Tauri `generate_context!()` 与 pnpm 测试所需）。
- 验证期间并行角色写入的未跟踪证据目录 `tests/evidence/TASK-I1.1-010/{e2e,reviews,security,verifier}/` 保持原样，未触碰。
- 所有日志落在 `/tmp/qa2_i1_1_010/*`，未写入仓库（本报告除外）。

---

## 1. G-AUTO — 单元 / Lint / Typecheck

| # | 精确命令（cwd） | Exit | 计数 / 结果 |
|---|---|---:|---|
| A1 | `cd …/src-tauri && cargo test --workspace` | **0** | 7 crate 共 **115 passed / 0 failed**（adapters 14、application 10、daemon 31、domain 5、infrastructure 50、ipc 3、ports 2）；7 个 doc-test target 各 0 test |
| A2 | `cd …/src-tauri && cargo clippy --workspace --all-targets -- -D warnings` | **0** | 7 crate 全部 `Finished dev`，**0 warning / 0 error** |
| A3 | `cd …/src-tauri && cargo fmt --all --check` | **0** | 输出 0 字节，无 diff（等价 CI `cargo fmt --check`） |
| A4 | `cd <worktree> && cargo test --manifest-path src-tauri/desktop/Cargo.toml` | **0** | lib 单测 64 + 集成 `tests/supervisor_live.rs` 4 = **68 passed / 0 failed**；2 个 doc-test 0 test |
| A5 | `cd <worktree> && pnpm --dir src test` | **0** | `tsc` + `node --test dist/*.test.js` **51 passed / 0 failed** + `test:components` **32 passed / 0 failed** = **83 passed / 0 failed** |
| A6 | `cd <worktree> && pnpm --dir src run typecheck` | **0** | `tsc --noEmit` ×3（tsconfig / web / node）全部 0 error |

A1 中 TC-038 相关测试全部 `ok`：`supervisor.rs:3156`（helpers）、`:3196`（failure/bad cid/stage）、`:3213`（boundary 8..=128）、`:3223`（recovery）、`:3239`（redaction/secret scan）、`:3265`（bearer redaction）。

A4 中 TC-038 全部 `ok`：`desktop/src/daemon.rs:1462/1475/1489`、`desktop/src/lib.rs:697/718/735`；真实 `--daemon` 集成 `desktop/tests/supervisor_live.rs:86`（`tc025_tc106_live_daemon_bridge_delegation_and_shutdown`）在 `:159-168` 对账真实 stdout 的 `correlation_id` / `causation_id` / `log_schema`。

A5 中 TC-038 全部 `ok`：`src/src/ipc.test.ts:517/536/548/571/583/596`。

**G-AUTO 判定：PASS**（A1–A6 全 exit 0；共 115+68+83=266 个测试通过；成功/失败/边界/恢复与 AC-02 负向扫描均通过；非恒定/mock 性见 §4）。

---

## 2. G-INT — 集成 / 契约 / 回归

所有 Python 命令 cwd = worktree root。

| # | 精确命令 | Exit | 计数 / 结果 |
|---|---|---:|---|
| I1 | `python3 scripts/check_toolchain.py` | **0** | 5 pinned tools / 7 members |
| I2 | `python3 scripts/check_licenses.py` | **0** | Rust 7 local / 21 pinned third-party；node license 全白名单 |
| I3 | `python3 scripts/lint_sql.py` | **0** | 6 file(s) |
| I4 | `python3 tests/test_document_contracts.py` | **0** | commands=143 events=60 schema_defs=240 tasks=132 cards=132 requirements=91 tests=108 pages=30；017 additive-only 守卫通过 |
| I5 | `python3 tests/test_schema_invariants.py` | **0** | 25 accept/reject + 017 additive-only，`foreign_key_check []`，ALL INVARIANT TESTS PASSED |
| I6 | `python3 tests/test_task_readiness.py` | **0** | total=132 spec_ready=132 lifecycle_ready=8 claimed=1 completed=17 in_refinement=106 |
| I7 | `python3 tests/test_client_validation_contracts.py` | **0** | tasks=132 acceptance_criteria=373 scenarios=373 verification_methods=6 iterations=11 sessions=10；`:39` 断言 TC-105/106/109 ∈ task.test_ids |
| I8 | `python3 scripts/ci_plan_sync.py` | **0** | 17 steps 与 `ci.yml` 镜像一致、cargo.lock digest current |
| I9 | `python3 tests/test_ci_plan_sync_guard.py` | **0** | disguised setup / continue-on-error / `if:false` / typo flags / 同步删步均被拒绝 |
| I10 | `python3 tests/test_doc_encoding.py` | **1**（当前 worktree）/ **0**（clean 同 SHA） | 当前 worktree 因并行角色未跟踪无后缀二进制 `…/verifier/round-20261212/scripts/axctl`（`axscrollset` 同）抛 `UnicodeDecodeError`；该文件不在 HEAD。clean checkout（同 SHA）复验 **3007 files UTF-8 strict decode PASS / 384 binary skipped**，exit 0。见 F-01 |
| I11 | `cd docs && sha256sum -c SHA256SUMS.txt` | **0** | **831 行 OK / 0 FAILED** |
| I12 | TEP jsonschema（下方命令） | **0** | 2 文件 valid / 0 errors；`Draft202012Validator.check_schema` 通过 |

I12 精确命令（Python here-doc，未写入仓库）：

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

schema：`.maestro/schemas/task-execution-plan.schema.json`（draft 2020-12）；目标 TEP `docs/iterations/i1.1/TASK-I1.1-010/TASK-EXECUTION-PLAN.yaml`。

**G-INT 判定：PASS**（I1–I9、I11–I12 全 exit 0；I10 在 clean 同 SHA 复验 exit 0，当前 worktree 失败源为未跟踪并行产物 F-01，与 PR Head 内容无关）。

---

## 3. TEP 闸门映射

`docs/iterations/i1.1/TASK-I1.1-010/TASK-EXECUTION-PLAN.yaml`：`G-AUTO`（`:330-340`）、`G-INT`（`:342-355`）均 `applicability: required`、`required_role: qa_verifier`。本报告即两闸证据。对应：`commands_with_exit_codes / cargo_*_exit_code`→§1；`tc038_success_failure_boundary_recovery_results / cid_validation_and_redaction_assertions`→§1 A1/A4/A5 + §4；`*_guard_exit`→§2 I4–I9；`contract_1_6_0_fields_unchanged`→I4/I5；`supervisor_and_db_regression_results`→A1/A4；`plan_schema_validation_exit_code`→I12。`G-CLIENT`（`:357-375`）`required_role: client_operation_verifier`，**不在本 verifier 委托范围**，见 §5/§7。

---

## 4. 变异 / 负向探针（证明测试会 RED）

方法：`git worktree add --detach /tmp/qa2_i1_1_010_mut 7b77d065…` 建立 clean 副本，仅在副本内编辑；每个探针变异后运行目标测试，随后 `git checkout -- .` 还原。Rust 探针用独立 `CARGO_TARGET_DIR`，TS 探针 symlink 原 `src/node_modules`。**原 worktree 未被修改、HEAD 未变；临时 worktree 已删除。**

| 探针 | 变异（仅临时副本） | 精确命令（cwd） | Exit | RED 证据 |
|---|---|---|---:|---|
| M1 恒定 cid | `newCorrelationId()` 恒定返回 `cid-00000000-0000-4000-8000-000000000000`（`src/src/shared/api/ipc.ts:408`） | `pnpm --dir src test` | **1** | `not ok 9 - TC-043 correlation id: every operation gets a fresh uuid-v4-backed id`；`operator: 'notStrictEqual'`；50 pass / 1 fail |
| M2 禁用脱敏 | `sanitize_log_line()` 首行 `return line.to_string();`（`supervisor.rs:978`） | `src-tauri && cargo test -p maestro-daemon tc038_secret_scan_and_redaction_never_emit_credential_values` | **101** | `... FAILED`；panic `supervisor.rs:3249` “negative secret scan must find 0 hits”；0 passed / 1 failed / 30 filtered |
| M3 放宽 causation 正则 | `CAUSATION_ID_PATTERN` 由 `^cause-(?:command\|event\|attempt\|host)-(?:[0-9a-f]{16}\|unavailable)(?![\s\S])` 放宽为 `/^cause-.*/`（`ipc.ts:42`） | `pnpm --dir src test` | **1** | `not ok 31 - TC-038 failure: malformed diagnostic metadata fails closed`、`not ok 32 - ... causation suffix must be the frozen bounded token`（`cause-command-any-free-text`）；49 pass / 2 fail |
| M4 禁用前端脱敏 | `redactDiagnosticText()` 首行 `return value;`（`ipc.ts:260`） | `pnpm --dir src test` | **1** | `not ok 35 - TC-038 AC-02: redaction has zero credential hits and keeps stable tokens`；“secret scan must find zero hits”；50 pass / 1 fail |

证据：`/tmp/qa2_i1_1_010/mut_{M1,M2,M3,M4}.log`、`mutations_summary.txt`。结论：**4 个探针全部按预期 RED**，证明 cid 新鲜度、causation 正则、Rust/TS 双侧脱敏均为真实逻辑且被现有测试覆盖；全部已还原，最终临时副本 tracked diff 为空。

---

## 5. 测试 ID 映射（TC-038 / 105 / 106 / 109）

| TC | 测试 / 位置 | 命令 | 结果 | 闸门 |
|---|---|---|---|---|
| TC-038 | Rust `supervisor.rs:3156/3196/3213/3223/3239/3265`、`desktop/src/lib.rs:697/718/735`、`desktop/src/daemon.rs:1462/1475/1489`、集成 `supervisor_live.rs:86`；TS `ipc.test.ts:517/536/548/571/583/596`；M2/M3/M4 RED | A1、A4、A5 | **PASS** | G-AUTO + G-INT |
| TC-105 | 契约层 `tests/test_client_validation_contracts.py:39`（TC-105 ∈ test_ids）；TS `ipc.test.ts:167/179/352/614`（health/db facade 字段保真与 cid 映射）。**真实 GUI 场景 `CLIENT-TASK-I1.1-010-01/02` 由 `client_operation_verifier` 在真实 Maestro Desktop Client 上执行，属 G-CLIENT 硬门** | I7、A5；真实 GUI **不在本委托** | 契约/单元层 **PASS**；真实 GUI **NOT_TESTED（G-CLIENT-owned）** | 不在本闸（G-CLIENT 单独判定） |
| TC-106 | `supervisor.rs:2253`；`desktop/src/client.rs`、`desktop/src/daemon.rs:1213`、`desktop/src/db.rs`、`desktop/src/lib.rs`；集成 `supervisor_live.rs:86`；TS `ipc.test.ts:188/203/366/390/402/614`；契约 I7 | A1、A4、A5、I7 | **PASS**（幂等/重复 shutdown/DB replay 回归） | G-AUTO + G-INT |
| TC-109 | `tests/test_schema_invariants.py`、`tests/test_document_contracts.py`（1.6.0 additive-only）、`tests/test_client_validation_contracts.py:39`；TS `ipc.test.ts:218/226/485/492/614`；I11 摘要校验、I12 TEP schema | I4、I5、I7、I11、I12、A5 | **PASS** | G-INT（含 G-AUTO 单元） |

---

## 6. 发现（Findings）

- **F-01（Info / 环境污染，非 PR 缺陷）**：`tests/test_doc_encoding.py` 在共享 worktree exit 1，触发点是并行客户端验证角色写入的**未跟踪、无后缀**二进制 `scripts/axctl` / `axscrollset`；guard 的 `EXCLUDED_SUFFIXES` 不豁免无后缀二进制。同 SHA clean checkout 复验 exit 0（3007 文件 / 384 二进制跳过）。不回滚他人证据、不修改 guard；G-INT 按 PR Head 内容判 PASS。
- **F-02（Info / 范围）**：TC-105 真实客户端 GUI 两场景按 TEP `:357` 属 G-CLIENT、`client_operation_verifier` 专属；本 verifier 仅 G-AUTO/G-INT，真实 GUI **NOT_TESTED，非缺陷**，不得用本报告替代 G-CLIENT 判定。
- **F-03（Info / 执行上下文）**：workspace cargo 命令 cwd 为 `src-tauri`（`ci.yml:74-82`），仓库根无 `Cargo.toml`；A4 依赖 gitignored 的 `src/dist/web/`，干净 checkout 需先构建前端。
- 无 High / Medium 严重度发现。

---

## 7. 闸门判定汇总

| Gate | 判定 | 证据 |
|---|---|---|
| **G-AUTO** | **PASS** | §1 A1–A6 全 exit 0（115+68+83 测试）；§4 M1/M3 RED 证明 cid/causation 非恒定，M2/M4 RED 证明 Rust/TS 脱敏真实有效 |
| **G-INT** | **PASS** | §2 I1–I9/I11–I12 全 exit 0；I10 clean 同 SHA 复验 exit 0，当前 worktree 失败源为未跟踪并行产物（F-01） |
| G-CLIENT | **NOT_TESTED**（不在本委托） | TEP `:357` 指定 `client_operation_verifier`；TC-105 真实 GUI 须独立执行 |

---

## 8. 结论

在 PR #88 Head `7b77d065072bee130e697e4e49b378cf4a2db9e2` 上，**Round 2 的 G-AUTO 与 G-INT 均判 PASS**：全部指定命令在正确 CI 上下文按原字符串执行，A1–A6 全 exit 0（266 个测试通过）且 3 次 typecheck 通过；Python 守卫、831 行摘要校验与 TEP jsonschema（2 valid）全绿；4 个变异探针全部 RED，证明 correlation/causation 与双侧脱敏不是恒定/mock。TC-038/106/109 通过；TC-105 真实 GUI 属 G-CLIENT、本闸 NOT_TESTED。唯一环境发现 F-01 为并行未跟踪无后缀二进制导致的编码守卫误报，clean 同 SHA 复验为 0。验证全程未修改源码、未 commit、未 merge；仅写入本报告。
