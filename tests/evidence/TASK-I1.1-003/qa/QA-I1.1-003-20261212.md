# QA-I1.1-003 — 独立 QA 验证报告（G-AUTO / G-INT）

| 属性 | 值 |
|---|---|
| 报告 ID | QA-I1.1-003-20261212 |
| 任务 | TASK-I1.1-003 — Daemon 单实例生命周期与进程监督 |
| PR / Head SHA | #83 / `2e535d2cd33ac1c212eb1fb1cd86c31c749c7d83` |
| Base SHA | `d80267d744cc63ac2739bb3c42e863a1702ac1f5` |
| Worktree | `/Users/xuesh/www/Maestro-worktrees/TASK-I1.1-003` |
| 验证角色 | 独立 QA Verifier（非 Implementer，未修改源码/未 commit/未 merge） |
| 日期 / UTC | 2026-12-12 / 2026-12-12T08:24:37Z |
| 环境 | macOS Darwin；rustc/cargo `1.98.1 (48a229cea / 797e8a9bc)`；Python `3.13.12`；jsonschema `4.26.0` |

## 0. 验证前置状态

- `git -C <worktree> rev-parse HEAD` = `2e535d2cd33ac1c212eb1fb1cd86c31c749c7d83`（与 PR Head 完全一致）。
- `git -C <worktree> diff --name-only d80267d..HEAD` = 3 文件：`maestro-application/src/lib.rs`、`maestro-daemon/src/supervisor.rs`、`tests/evidence/TASK-I1.1-003/IMPLEMENTION-NOTES.md`（仅两冻结 crate + evidence）。
- 验证期间 tracked 树始终 clean（`git status --short` 无 tracked 变更）；仅见一个并行 agent 创建的未跟踪 `tests/evidence/TASK-I1.1-003/security/` 目录，非本报告创建/修改。
- `src/dist/web/` 构建产物已存在于 worktree（`.gitignore`，不在 diff），满足 Tauri `generate_context!()` 前置条件。

---

## 1. G-AUTO — 自动化单元 / Lint / Typecheck

| # | 精确命令（cwd） | Exit | 计数 / 结果 |
|---|---|---|---|
| A1 | `cd /Users/xuesh/www/Maestro-worktrees/TASK-I1.1-003/src-tauri && cargo test --workspace` | **0** | 104 unit tests passed / 0 failed（adapters 14、application 8、daemon 22、domain 5、infrastructure 50、ipc 3、ports 2）；7 个 doc-test target 各 0 test、0 failed |
| A2 | `cd .../src-tauri && cargo clippy --workspace --all-targets -- -D warnings` | **0** | 7 crate 全部 `Finished dev`；0 warning / 0 error |
| A3 | `cd .../src-tauri && cargo fmt --check` | **0** | 无 diff、无输出 |
| A4 | `cd <worktree> && cargo test --manifest-path src-tauri/desktop/Cargo.toml` | **0** | 58 unit tests passed + 1 integration test passed / 0 failed；2 个 doc-test target 0 test |

证据：`/tmp/qa_i1_1_003_cargo_test_workspace2.log`、`/tmp/qa_i1_1_003_clippy.log`、`/tmp/qa_i1_1_003_fmt.log`、`/tmp/qa_i1_1_003_desktop_test.log`。

关键测试点（G-AUTO）：
- `supervisor::tests::tc025_probe_reads_real_publication_and_real_jsonrpc_fields` — `src-tauri/crates/maestro-daemon/src/supervisor.rs:1330`（真实 publication + 真实 loopback 字段，含 `loopback.count()==1`）。
- `supervisor::tests::tc003_instance_decision_already_running_is_real_and_conflict_fails_closed` — `supervisor.rs:1745`（AlreadyRunning 幂等 + 身份冲突 fail closed）。
- `supervisor::tests::tc003_read_crash_evidence_distinguishes_all_five_reasons` — `supervisor.rs:1870`。
- `supervisor::tests::tc003_identity_mismatch_is_crash_evidence_and_never_a_snapshot` — `supervisor.rs:1931`。
- `supervisor::tests::tc003_duplicate_shutdown_is_idempotent_without_a_second_exit` — `supervisor.rs:2071`（关键：publication 故意不置 stopped，只有进程内 memo 阻止二次退出）。
- `supervisor::tests::tc106_repeated_shutdown_is_idempotent_and_stable` — `supervisor.rs:1431`。
- `supervisor::tests::tc003_real_daemon_process_publication_and_loopback` — `supervisor.rs:2128`（真实 OS 子进程 bind/publication/heartbeat/loopback）。
- `lifecycle::tests::tc003_*`（4 条纯策略）— `src-tauri/crates/maestro-application/src/lib.rs:190,213,229,255`。
- Desktop 回归：`bridge::tests::tc025_status_and_shutdown_are_delegated_through_supervisor_api` — `src-tauri/desktop/src/bridge.rs:230`；多条 `tc106_*`（client/daemon/db/lib）；真实集成 `tc025_tc106_live_daemon_bridge_delegation_and_shutdown` — `src-tauri/desktop/tests/supervisor_live.rs:69`。

**G-AUTO 判定：PASS**（A1–A4 全 exit 0；成功/冲突/边界/恢复路径均覆盖；见 §4 变异测试证明非恒定/mock）。

---

## 2. G-INT — 集成 / 契约 / 回归

所有 Python 与脚本命令 cwd = worktree root。

| # | 精确命令 | Exit | 计数 / 结果 |
|---|---|---|---|
| I1 | `python3 tests/test_document_contracts.py` | **0** | PASS：commands=143、events=60、schema_defs=240、tasks=132、cards=132、requirements=91、tests=108、pages=30；含 TASK-I1.1-017 additive-only SystemStatus 守卫 |
| I2 | `python3 tests/test_schema_invariants.py` | **0** | ALL INVARIANT TESTS PASSED：27 条 accept/reject + foreign_key_check [] |
| I3 | `python3 tests/test_client_validation_contracts.py` | **0** | PASS：tasks=132、acceptance_criteria=373、scenarios=373、verification_methods=6、iterations=11、sessions=10；`:39` 断言 TC-105/106/109 ∈ task.test_ids |
| I4 | `python3 tests/test_task_readiness.py` | **0** | PASS：total=132、spec_ready=132、lifecycle_ready=9、claimed=1、completed=16、in_refinement=106 |
| I5 | `python3 tests/test_doc_encoding.py` | **0** | PASS：UTF-8 严格解码 2883 文件、跳过 302 二进制 |
| I6 | `python3 scripts/ci_plan_sync.py` | **0** | PASS：17 steps 与 ci.yml 镜像一致、cargo.lock digest 当前（`tests/test_ci_plan_sync_guard.py` 为反向守卫） |
| I7 | `cd docs && shasum -a 256 -c SHA256SUMS.txt` | **0** | 827 行全部 `OK`、0 失败 |
| I8 | TEP jsonschema 校验（见下方命令） | **0** | 2 文件 valid / 0 errors：`docs/templates/task-execution-plan.yaml`、`docs/iterations/i1.1/TASK-I1.1-003/TASK-EXECUTION-PLAN.yaml`；`Draft202012Validator.check_schema` 通过 |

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
          'docs/iterations/i1.1/TASK-I1.1-003/TASK-EXECUTION-PLAN.yaml']:
    errs = list(v.iter_errors(yaml.safe_load(Path(t).read_text())))
    assert not errs, (t, errs)
PY
```
schema 路径：`.maestro/schemas/task-execution-plan.schema.json`（`$schema` draft 2020-12，`additionalProperties:false`，`schema_version const 2`）。
证据日志：`/tmp/qa_i1_1_003_{test_document_contracts,test_schema_invariants,test_client_validation_contracts,test_task_readiness,test_doc_encoding}.log`、`/tmp/qa_i1_1_003_ci_plan_sync.log`、`/tmp/qa_i1_1_003_shasum.log`。

回归覆盖：I1/I2/I3 证明 contracts 1.6.0 字段 additive-only、SystemStatus/ShutdownRequest 未变（017 守卫仍绿）；A4 内 desktop path 依赖、system/db 命令与 015/016/017 行为回归均绿；I6/I7 证明 CI 镜像与文档摘要一致。

**G-INT 判定：PASS**（I1–I8 全 exit 0；桌面真实 `--daemon` 集成见 A4 / §4）。

---

## 3. TEP 校验

`G-AUTO` / `G-INT` 在本任务 TEP（`TASK-EXECUTION-PLAN.yaml:188-221`）中均为 `applicability: required`、`required_role: qa_verifier`。本报告即为这两闸证据。TEP 自身通过 I8 schema 校验（0 errors）。TEP 要求 `tc025_tc034_tc042_tc105_tc106_tc109_results`（`:214`），逐项映射见 §5。

---

## 4. 变异 / 负向探针（证明测试会 RED）

方法：在 `/tmp` 用 `git worktree add --detach /tmp/qa_i1_1_003_mut 2e535d2...` 建立临时副本，仅在副本内编辑；每次变异后运行目标测试；结束后 `git checkout --` 还原并 `git worktree remove --force /tmp/qa_i1_1_003_mut`。**原 repo 未被修改，临时 worktree 已删除，原 worktree HEAD 仍为 `2e535d2...`。**

| 探针 | 变异操作（临时副本） | 精确命令（cwd `/tmp/qa_i1_1_003_mut/src-tauri`） | Exit | RED 证据 |
|---|---|---|---|---|
| M1 | `instance_decision()` 开头 `return Ok(InstanceDecision::StartNew);`（恒定化单实例决策，跳过真实 publication/loopback 证据） | `cargo test -p maestro-daemon tc003_instance_decision_already_running_is_real_and_conflict_fails_closed` | **101** | `... FAILED`；panic `supervisor.rs:1767`（断言 `AlreadyRunning` ≠ `StartNew`）；0 passed / 1 failed / 21 filtered |
| M2 | `read_crash_evidence()` 开头恒定返回 `CrashEvidence{ reason: Ok, detected:false, ... }`（绕过五类崩溃识别） | `cargo test -p maestro-daemon tc003_read_crash_evidence_distinguishes_all_five_reasons` | **101** | `... FAILED`；panic `supervisor.rs:1884`；0 passed / 1 failed / 21 filtered |
| M3 | `graceful_shutdown()` 中幂等门 `if gate.as_ref().is_some_and(...)` 改为 `if false`（绕过 shutdown 幂等 memo，允许二次 exit） | `cargo test -p maestro-daemon tc003_duplicate_shutdown_is_idempotent_without_a_second_exit` | **101** | `... FAILED`；panic `supervisor.rs:2095`（`loopback.count()!=1`）；0 passed / 1 failed / 21 filtered |
| M4 | `verify_identity()` 恒定跳过交叉校验（绕过 publication↔getStatus 身份核对） | `cargo test -p maestro-daemon tc003_identity_mismatch_is_crash_evidence_and_never_a_snapshot` | **101** | `... FAILED`；panic `supervisor.rs:1952`；0 passed / 1 failed / 21 filtered |

证据日志：`/tmp/qa_i1_1_003_mut_M1.log`、`_M2.log`、`_M3.log`、`_M4.log`。

结论：4 个负向探针全部按预期 RED（exit 101），证明 supervisor 的单实例判定、崩溃证据、shutdown 幂等、身份交叉校验均为真实逻辑而非恒定值/mock，且现有测试能捕获恒定化/绕过。

---

## 5. 测试 ID 映射（TC-025 / 034 / 042 / 105 / 106 / 109）

| TC | 覆盖位置（path:line） | 结果 | 闸门 |
|---|---|---|---|
| TC-025 | `supervisor.rs:1330`（真实 probe）；`supervisor.rs:1745`（AlreadyRunning/冲突 fail-closed）；`supervisor.rs:2128`（真实子进程）；`desktop/src/bridge.rs:230`（017 委托回归）；`desktop/tests/supervisor_live.rs:69`（真实 --daemon 集成）；M1/M4 RED | PASS | G-AUTO + G-INT |
| TC-034 | `maestro-application/src/lib.rs:190`（崩溃证据永不映射 Running）；`:213/:229/:255`（纯策略 token/mode/key）；`supervisor.rs:1870`（五类 reason）；TEP `:126` 明确以 maestro-application 纯规则 + supervisor 证据边界承载 TC-034/042；M2 RED | PASS（行为覆盖） | G-AUTO + G-INT |
| TC-042 | `supervisor.rs:1431/:2071`（shutdown 幂等、无二次 exit）；`:1473`（mode code 不漂移）；`maestro-application/src/lib.rs:229/:255`；TEP `:126`；M3 RED | PASS（行为覆盖） | G-AUTO + G-INT |
| TC-105 | `tests/test_client_validation_contracts.py:39`（契约层断言 TC-105 ∈ test_ids）；真实 GUI 三场景属 G-CLIENT | **NOT_TESTED**（本 verifier 仅 G-AUTO/G-INT；真实客户端操作由 `client_operation_verifier` 执行） | 不在本闸 |
| TC-106 | `supervisor.rs:1431`、desktop `client/daemon/db/lib` 多条 `tc106_*`、`desktop/tests/supervisor_live.rs:69`、`tests/test_client_validation_contracts.py:39`；M3 RED | PASS | G-AUTO + G-INT |
| TC-109 | `tests/test_schema_invariants.py`（27 反例 + FK）；`tests/test_document_contracts.py`（additive-only 守卫）；`tests/test_client_validation_contracts.py:39/:67-80`；I8 TEP schema 校验；I7 摘要校验 | PASS | G-INT |

说明：本代码库测试函数以任务号 `tc003_*` / `tc043_*`（017 遗留）命名，未见字面 `tc034`/`tc042` 函数；TC-034/042 按 TEP `:126` 的约定由 maestro-application 纯策略测试 + supervisor 崩溃/关闭证据测试**行为性承载**，非按字面 TC 号命名。详见 §6 发现 F-01。

---

## 6. 发现（Findings，含严重度）

- **F-01（Low / 可追溯性）**：无字面命名 `tc034` / `tc042` 的测试函数；TC-034/042 由 `tc003_*`（application 纯策略 + supervisor 证据）行为性覆盖，符合 TEP `TASK-EXECUTION-PLAN.yaml:126` 的授权，但若 CI/门禁用字面 `tc025_tc034_tc042_...` 字符串匹配（TEP `:214`）会找不到对应名。建议补一份 TC→测试名映射或在证据中显式声明行为等价，不影响功能正确性。
- **F-02（Info / 范围）**：TC-105 真实客户端 GUI 三场景（CLIENT-TASK-I1.1-003-01/02/03）属 `client_operation_verifier` 的 G-CLIENT 硬门；本报告按委托范围仅执行 G-AUTO/G-INT，故 TC-105 标记 NOT_TESTED，**非缺陷**。
- **F-03（Info / 环境前置）**：A4 依赖 gitignored 的 `src/dist/web/` 构建产物；完全干净的 checkout 首次运行 A4 会因 Tauri `generate_context!()` 找不到前端而 exit 101（见 `IMPLEMENTATION-NOTES.md:59-62`，本 worktree 已预构建故 A4 exit 0）。CI/复现需先构建前端，非本改动缺陷。

无 High / Medium 严重度发现。

---

## 7. 闸门判定汇总

| Gate | 判定 | 证据 |
|---|---|---|
| **G-AUTO** | **PASS** | 本报告 `:23-30`（§1 A1–A4 表）；`:94-106`（§4 M1–M4 RED）；关键测试 §1 路径行 |
| **G-INT** | **PASS** | 本报告 `:49-62`（§2 I1–I8 表）；`:69`（I8 命令）；§4 真实 --daemon 集成；§5 契约回归 |

---

## 8. 结论

在 PR #83 Head `2e535d2...` 上，**G-AUTO 与 G-INT 均判定 PASS**：全部 12 条冻结/指定命令 exit 0，104+59 单元测试与 1 条真实 `--daemon` 集成测试通过，clippy/fmt 干净，827 份文档摘要与 2 份 TEP schema 校验通过；4 个变异/负向探针全部 RED，证明 supervisor 新逻辑真实有效、现有测试具备检出能力。TC-025/034/042/106/109 通过；TC-105 属 G-CLIENT，本闸 NOT_TESTED。唯一中发现为 F-01（Low，TC-034/042 命名可追溯性），不阻断两闸通过。验证全程未修改源码、未 commit、未 merge。
