# QA2-I1.1-003 — 独立 QA 验证报告（Round 2 / G-AUTO + G-INT）

| 属性 | 值 |
|---|---|
| 报告 ID | QA2-I1.1-003-20261212 |
| 任务 | TASK-I1.1-003 — Daemon 单实例生命周期与进程监督（含 PCR-002 跨进程实例锁） |
| PR / Head SHA | #83 / `bea36c891332f2d82ed8714343da7941ebdec11d` |
| 旧证据作废 | 旧 QA Round-1 报告 `QA-I1.1-003-20261212.md` 基于 `2e535d2cd33ac1c212eb1fb1cd86c31c749c7d83`，在新 Head 上全部失效，本报告为重跑结果 |
| Worktree | `/Users/xuesh/www/Maestro-worktrees/TASK-I1.1-003` |
| 验证角色 | 独立 QA Verifier（非 Implementer；未修改源码、未 commit、未 merge） |
| 日期 / UTC | 2026-12-12 / `2026-12-12T08:50:43Z` |
| 环境 | macOS Darwin；rustc/cargo `1.98.1`；Python `3.13.12`；jsonschema `4.26.0`；sha256sum（`/sbin/sha256sum`） |

## 0. 前置核验

- `git rev-parse HEAD` = `bea36c891332f2d82ed8714343da7941ebdec11d`（与 PR #83 Head 一致）。
- 新 Head 相对旧 QA Head 的源码变更：`maestro-application/src/lib.rs`（新增 `lease_release_on_cancel` / `restart_claim` 纯策略）、`maestro-daemon/src/supervisor.rs`（新增 std-only `InstanceLock` 及 `acquire/refresh/release`、锁一致性并入 `instance_decision`）、`desktop/src/daemon.rs`（bind 前 acquire、publish 后 refresh、owner-only release）、`desktop/tests/supervisor_live.rs`（两真实 `--daemon` 进程争锁测试）及对应文档/摘要。
- 验证全程原 worktree tracked 树 clean；`git status --short` 仅见并行 agent 创建的未跟踪 `tests/evidence/.../{qa,reviews,security,e2e,verifier}/` 目录，非本报告触碰。验证结束后 HEAD 仍为 `bea36c89…`（未变）。
- `src/dist/web/` 已存在，满足 Tauri `generate_context!()` 前置条件。

---

## 1. G-AUTO — 自动化单元 / Lint / Format

| # | 精确命令（cwd） | Exit | 计数 / 结果 |
|---|---|---|---|
| A1 | `cargo test --workspace`（cwd `src-tauri`） | **0** | 109 unit tests passed / 0 failed（adapters 14、application 10、daemon 25、domain 5、infrastructure 50、ipc 3、ports 2）；7 个 doc-test target 各 0 test / 0 failed |
| A2 | `cargo clippy --workspace --all-targets -- -D warnings`（cwd `src-tauri`） | **0** | `Finished dev`；0 warning / 0 error |
| A3 | `cargo fmt --check`（cwd `src-tauri`） | **0** | 输出为空（0 字节），无 diff |
| A4 | `cargo test --manifest-path src-tauri/desktop/Cargo.toml`（cwd worktree root） | **0** | 58 unit + 2 integration passed / 0 failed；1 个 doc-test target 0 test |

A4 的两条真实集成测试均通过：`tc001_cross_process_instance_lock_single_owner_and_publication`（`desktop/tests/supervisor_live.rs:192`）、`tc025_tc106_live_daemon_bridge_delegation_and_shutdown`（`:69`）。日志中 5 处 "FAILED" 字符串来自文件名（如 `...-failed.png` 测试夹具），非失败用例。

关键测试点：
- `supervisor.rs:1818` `tc025_probe_reads_real_publication_and_real_jsonrpc_fields`；`:2233` `tc003_instance_decision_already_running_is_real_and_conflict_fails_closed`；`:2358` `tc003_read_crash_evidence_distinguishes_all_five_reasons`；`:2419` `tc003_identity_mismatch_is_crash_evidence_and_never_a_snapshot`；`:2559` `tc003_duplicate_shutdown_is_idempotent_without_a_second_exit`；`:2616` `tc003_real_daemon_process_publication_and_loopback`。
- 新增 literal TC 测试：`supervisor.rs:2677` `tc034_instance_lock_release_requires_matching_owner`；`:2730` `tc042_stale_lock_recovery_has_single_winner_and_fails_closed`；`:2817` `tc003_corrupt_lock_never_starts_or_stales_a_second_daemon`；`maestro-application/src/lib.rs:296` `tc034_cancel_releases_a_lease_only_for_the_matching_owner`、`:321` `tc042_daemon_restart_never_preempts_a_live_foreign_owner`。
- Desktop 委托回归：`desktop/src/bridge.rs:230` `tc025_status_and_shutdown_are_delegated_through_supervisor_api`。

证据日志：`/tmp/qa2_i1_1_003_{test_workspace,clippy,fmt,desktop_test}.log`。

**G-AUTO 判定：PASS**（A1–A4 全 exit 0；成功/冲突/边界/恢复/争锁路径均覆盖；§3 变异探针证明非恒定/mock）。

---

## 2. G-INT — 集成 / 契约 / 回归

所有 Python 与脚本命令 cwd = worktree root。

| # | 精确命令 | Exit | 计数 / 结果 |
|---|---|---|---|
| I1 | `python3 tests/test_document_contracts.py` | **0** | PASS：commands=143、events=60、schema_defs=240、tasks=132、cards=132、requirements=91、tests=108、pages=30；含 TASK-017 additive-only SystemStatus 守卫 |
| I2 | `python3 tests/test_schema_invariants.py` | **0** | ALL INVARIANT TESTS PASSED：2 accept + 23 reject + 1 additive-only（共 26 PASS 行），foreign_key_check [] |
| I3 | `python3 tests/test_client_validation_contracts.py` | **0** | PASS：tasks=132、acceptance_criteria=373、scenarios=373、verification_methods=6、iterations=11、sessions=10；`:39` 断言 TC-105/106/109 ∈ task.test_ids |
| I4 | `python3 tests/test_task_readiness.py` | **0** | PASS：total=132、spec_ready=132、lifecycle_ready=9、claimed=1、completed=16、in_refinement=106 |
| I5 | `python3 tests/test_doc_encoding.py` | **0** | PASS：UTF-8 严格解码 2887 文件、跳过 302 二进制 |
| I6 | `python3 scripts/ci_plan_sync.py` | **0** | PASS：17 steps 与 ci.yml 镜像一致、cargo.lock digest 当前 |
| I7 | `cd docs && sha256sum -c SHA256SUMS.txt` | **0** | 828 行全部 `OK`、0 实际失败（5 处含 "failed" 字样的行为夹具文件名，均 OK） |
| I8 | TEP jsonschema 校验（下方命令） | **0** | 2 文件 valid / 0 errors |
| I9 | `python3 tests/test_ci_plan_sync_guard.py`（CI doc_guards 反向守卫，本报告补跑） | **0** | PASS |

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
schema：`.maestro/schemas/task-execution-plan.schema.json`（draft 2020-12）。新 Head 的 TEP `task_spec_sha256` = `88665a5961db90b800bda4728f7a392f5cd0f3bebea02926dad9018343275b17`，`schema_version: 2`，I8 校验 0 errors。

证据日志：`/tmp/qa2_i1_1_003_{test_document_contracts,test_schema_invariants,test_client_validation_contracts,test_task_readiness,test_doc_encoding,ci_plan_sync,sha256sum,tep_schema}.log`。

回归覆盖：I1/I2/I3 证明契约 1.6.0 additive-only、SystemStatus/ShutdownRequest 未变；A4 证明确有 desktop path 依赖与 bridge 委托（017/015/016 行为回归绿）；I6/I7 证明 CI 镜像与文档摘要在新 Head 上一致（PCR-002 新增文档已同步 SHA256SUMS/FILE_INDEX）。

**G-INT 判定：PASS**（I1–I9 全 exit 0）。

---

## 3. 变异 / 负向探针（证明测试会 RED）

方法：在 `/tmp/qa2_mut` 用 rsync 复制全部源码 + 构建缓存（**排除 .git**，非 git worktree），仅在副本内编辑；每次变异后跑目标测试，结束后从 `/tmp/qa2_{supervisor,daemon}.pristine` 还原。**原 repo 未被修改**；最终两文件与 worktree 逐字节一致（`diff -q` 无输出）；临时副本已删除，原 worktree HEAD 仍为 `bea36c89…`。

| 探针 | 变异操作（仅临时副本） | 精确命令（cwd） | Exit | RED 证据 |
|---|---|---|---|---|
| M1 | `instance_decision()` 开头 `return Ok(InstanceDecision::StartNew);`（恒定化单实例决策，跳过真实锁/publication/IPC） | `cd /tmp/qa2_mut/src-tauri && cargo test -p maestro-daemon tc003_instance_decision_already_running_is_real_and_conflict_fails_closed` | **101** | `FAILED`；panic `supervisor.rs:2254` `assertion left == right failed`；0 passed / 1 failed / 24 filtered |
| M2 | `daemon.rs` 中 acquire 失败分支 `return 5;` 改为 `return 0;`（禁用锁获取守卫，争锁失败仍继续） | `cd /tmp/qa2_mut && cargo test --manifest-path src-tauri/desktop/Cargo.toml --test supervisor_live tc001_cross_process_instance_lock_single_owner_and_publication` | **101** | `FAILED`；panic `supervisor_live.rs:173` `second daemon must exit non-zero`；0 passed / 1 failed / 1 filtered（1.61s） |
| M3 | `InstanceLock::acquire` 的 `create_new(true)` 改为 `create(true).truncate(true)`（绕过两进程争锁的原子独占） | `cd /tmp/qa2_mut/src-tauri && cargo test -p maestro-daemon tc034_instance_lock_release_requires_matching_owner` | **101** | `FAILED`；panic `supervisor.rs:2690` `held: InstanceLock {…instance_id:"inst-034-other"…}`（竞争者错误获得锁）；0 passed / 1 failed / 24 filtered |
| M4 | `read_crash_evidence()` 开头恒定返回 `CrashEvidence{reason:Ok, detected:false, …}`（恒定化崩溃证据） | `cd /tmp/qa2_mut/src-tauri && cargo test -p maestro-daemon tc003_read_crash_evidence_distinguishes_all_five_reasons` | **101** | `FAILED`；panic `supervisor.rs:2370` `assertion left == right failed`；0 passed / 1 failed / 24 filtered |

证据日志：`/tmp/qa2_M{1,2,3,4}.log`（另 `/tmp/qa2_M2_daemon.log` 证明 daemon 侧纯单测不能替代真实两进程测试——daemon.rs 变异后它仍 PASS，必须由 M2 的 live 测试检出）。

还原验证：4 探针后 `diff -q` 两源文件 = worktree 原件；在还原副本上重跑 M1 目标测试 `test result: ok. 1 passed`。结论：4 个负向探针全部按预期 RED（exit 101），证明单实例判定、锁获取守卫、跨进程争锁原子性、崩溃证据识别均为真实逻辑，且现有测试具备检出能力。

---

## 4. 测试 ID 映射（TC-025 / 034 / 042 / 105 / 106 / 109）

| TC | 覆盖位置（path:line）与测试名 | 结果 | 闸门 |
|---|---|---|---|
| TC-025 | `supervisor.rs:1818 tc025_probe_reads_real_publication_and_real_jsonrpc_fields`；`:2233 tc003_instance_decision_already_running_is_real_and_conflict_fails_closed`；`:2616 tc003_real_daemon_process_publication_and_loopback`；`desktop/src/bridge.rs:230 tc025_status_and_shutdown_are_delegated_through_supervisor_api`；`desktop/tests/supervisor_live.rs:69 tc025_tc106_live_daemon_bridge_delegation_and_shutdown`、`:192 tc001_cross_process_instance_lock_single_owner_and_publication`；M1 RED | PASS | G-AUTO + G-INT |
| TC-034 | `maestro-application/src/lib.rs:296 tc034_cancel_releases_a_lease_only_for_the_matching_owner`（取消仅匹配 owner 释放 lease）；`supervisor.rs:2677 tc034_instance_lock_release_requires_matching_owner`（锁仅 owner 可释放）、`:2358 tc003_read_crash_evidence_distinguishes_all_five_reasons`（崩溃证据边界）；M4 RED | PASS | G-AUTO + G-INT |
| TC-042 | `maestro-application/src/lib.rs:321 tc042_daemon_restart_never_preempts_a_live_foreign_owner`（重启不抢占活 owner）；`supervisor.rs:2730 tc042_stale_lock_recovery_has_single_winner_and_fails_closed`（陈旧锁单赢 + fail closed）；M3 RED | PASS | G-AUTO + G-INT |
| TC-105 | `tests/test_client_validation_contracts.py:39`（契约层断言 TC-105 ∈ task.test_ids，I3 exit 0）；真实 GUI 三场景属 **G-CLIENT / client_operation_verifier** 所有 | **NOT_TESTED**（本 verifier 仅 G-AUTO/G-INT；真实客户端操作不在本闸，显式标注） | 不在本闸 |
| TC-106 | `supervisor.rs:1919 tc106_repeated_shutdown_is_idempotent_and_stable`、`:2559 tc003_duplicate_shutdown_is_idempotent_without_a_second_exit`；desktop `client::tests::tc106_*` / `daemon::tests::tc106_*` / `db::tests::tc106_*`；`desktop/tests/supervisor_live.rs:69`、`:192`；`tests/test_client_validation_contracts.py:39` | PASS | G-AUTO + G-INT |
| TC-109 | `tests/test_schema_invariants.py`（26 反例 + FK，I2）；`tests/test_document_contracts.py`（additive-only，I1）；`tests/test_client_validation_contracts.py:39/:67-80`（I3）；I8 TEP schema 校验；I7 摘要校验 | PASS | G-INT |

命令：`cargo test --workspace`（A1，覆盖全部 supervisor/application unit 测试）、`cargo test --manifest-path src-tauri/desktop/Cargo.toml`（A4，覆盖 bridge/live 集成）、各 Python guard（I1–I3）；探针命令见 §3。

说明：Round-1 的 F-01（无字面 `tc034`/`tc042` 函数）在新 Head 已消解——`supervisor.rs` 与 `maestro-application/src/lib.rs` 现有字面 `tc034_*`/`tc042_*` 测试，映射可直接按名命中。

---

## 5. 发现（Findings）

- **F-01（Resolved / Info）**：Round-1 记录的 TC-034/042 命名可追溯性问题已由新 Head 的字面 `tc034_*`/`tc042_*` 测试函数解决。
- **F-02（Info / 范围）**：TC-105 真实客户端 GUI 三场景属 `client_operation_verifier` 的 G-CLIENT 硬门；本委托范围仅 G-AUTO/G-INT，故显式 NOT_TESTED，**非缺陷**。
- **F-03（Info / 环境前置）**：A4 依赖 gitignored 的 `src/dist/web/` 构建产物；本 worktree 已预构建故 exit 0，干净 checkout 首次需先构建前端，非本改动缺陷。

无 High / Medium 严重度发现。

---

## 6. 闸门判定汇总

| Gate | 判定 | 证据 |
|---|---|---|
| **G-AUTO** | **PASS** | §1 A1–A4（全 exit 0）；§3 M1–M4 RED（证明真实逻辑 + 测试检出能力）；§4 TC 映射 |
| **G-INT** | **PASS** | §2 I1–I9（全 exit 0）；§4 TC-109 契约回归 |

## 7. 结论

在 PR #83 Head `bea36c891332f2d82ed8714343da7941ebdec11d` 上，**G-AUTO 与 G-INT 均 PASS**：12 条指定命令 + 1 条 CI 反向守卫全部 exit 0；109 个 workspace 单元测试 + 60 个 desktop 测试（含 2 条真实 `--daemon` 集成，其中一条为两进程争锁）通过；clippy/fmt 干净；828 份文档摘要与 2 份 TEP schema 校验通过；4 个变异/负向探针全部 RED（exit 101）。TC-025/034/042/106/109 通过；TC-105 属 G-CLIENT，本闸显式 NOT_TESTED。旧 Round-1 证据已作废，本报告为同一新 Head 上的完整重跑。验证全程未修改源码、未 commit、未 merge。
