# QA3-I1.1-003 — 独立 QA 验证报告（Round 3 / G-AUTO + G-INT）

| 属性 | 值 |
|---|---|
| 报告 ID | `QA3-I1.1-003-20261212` |
| 任务 | TASK-I1.1-003 — Daemon 单实例生命周期与进程监督（PCR-002 跨进程实例锁） |
| PR / Head SHA | #83 / `f029a979e5297e122f38015f02db63d71536e3be` |
| 旧证据 | `QA-I1.1-003-20261212.md`（`2e535d2…`）与 `QA2-I1.1-003-20261212.md`（`bea36c89…`）在本 Head **全部失效**，不得作为判据 |
| Worktree | `/Users/xuesh/www/Maestro-worktrees/TASK-I1.1-003` |
| 角色 | 独立 QA Verifier（非 Implementer）；未修改源码、未 commit、未 merge |
| 时间 / UTC | 2026-12-12 / `2026-12-12T09:23:52Z` |
| 环境 | macOS Darwin；rustc/cargo `1.98.1`；Node/pnpm `22.23.4 / 12.5.1`；Python `3.13.12`；PyYAML `6.0.4` / jsonschema `4.26.0`；`/sbin/sha256sum` |

## 0. 前置核验

- `git rev-parse HEAD` = `f029a979e5297e122f38015f02db63d71536e3be`，与委托指定 PR #83 Head 一致。
- 验证前按 CI 顺序补齐环境：`cd src && pnpm install --frozen-lockfile`（exit 0）、`python3 -m pip install --quiet -r tests/requirements.txt`（exit 0）。`src/dist/web/` 已存在，满足 Tauri `generate_context!()` 前置。
- 验证结束后 `git diff --stat` 为空、HEAD 未变；`git status --short` 仅见并行 agent 已存在的未跟踪 `tests/evidence/TASK-I1.1-003/{e2e,qa,reviews,security,verifier}/`。本报告是唯一新增文件。

---

## 1. G-AUTO — 精确命令、退出码与计数

所有命令均为委托指定的**原样命令**；cwd 见下表。日志：`/tmp/qa3_{test_workspace,clippy,fmt,desktop_test}.log`。

| # | 命令（cwd） | Exit | 计数 / 结果 |
|---|---|---|---|
| A1 | `cargo test --workspace`（`src-tauri`） | **0** | 7 个单测 target：**109 passed / 0 failed**（adapters 14、application 10、daemon 25、domain 5、infrastructure 50、ipc 3、ports 2）；7 个 doc-test target 各 0 test |
| A2 | `cargo clippy --workspace --all-targets -- -D warnings`（`src-tauri`） | **0** | `Finished dev`；0 warning / 0 error |
| A3 | `cargo fmt --check`（`src-tauri`） | **0** | 输出 0 字节，无 diff |
| A4 | `cargo test --manifest-path src-tauri/desktop/Cargo.toml`（worktree root） | **0** | **62 passed / 0 failed**：lib 单测 58、bin 0、`supervisor_live.rs` 集成 **4 passed**（`tc025_tc106_live_daemon_bridge_delegation_and_shutdown`、`tc001_cross_process_instance_lock_single_owner_and_publication`、`tc_sec2_concurrent_four_contenders_exactly_one_winner`、`tc_sec2_force_killed_owner_lock_is_acquirable_by_exactly_one_successor`）、doc-test 0 |

关键真实路径点（当前 Head 行号）：`supervisor.rs:1986` `tc025_probe_reads_real_publication_and_real_jsonrpc_fields`；`:2401` `tc003_instance_decision_already_running_is_real_and_conflict_fails_closed`；`:2526` `tc003_read_crash_evidence_distinguishes_all_five_reasons`；`:2727` 重复 shutdown 幂等；`:2784` 真实 daemon 进程 + loopback；`:2845` `tc034_*`；`:2889` `tc042_*`；`desktop/src/bridge.rs:230` bridge 委托。

**G-AUTO 判定：PASS**（A1–A4 全 exit 0；§3 四个变异探针全 RED，证明非恒定/mock）。

---

## 2. G-INT — CI Python 守卫、摘要与 TEP schema

所有 Python 命令 cwd = worktree root。日志：`/tmp/qa3_{check_toolchain,check_licenses,lint_sql,document_contracts,schema_invariants,doc_encoding,task_readiness,client_validation,ci_plan_sync,ci_plan_sync_guard,sha256sum,tep_schema}.log`。

| # | 精确命令 | Exit | 计数 / 结果 |
|---|---|---|---|
| I0a | `python3 -m pip install --quiet -r tests/requirements.txt`（CI setup） | **0** | 依赖就位 |
| I0b | `cd src && pnpm install --frozen-lockfile`（CI setup） | **0** | `typescript` 等就位 |
| I1 | `python3 scripts/check_toolchain.py` | **0** | PASS：5 pinned tools、7 workspace members |
| I2 | `python3 scripts/check_licenses.py` | **0** | PASS：Rust 7 local members + 21 pinned third-party；node 许可白名单全通过 |
| I3 | `python3 scripts/lint_sql.py` | **0** | PASS：6 file(s) |
| I4 | `python3 tests/test_document_contracts.py` | **0** | commands=143、events=60、schema_defs=240、tasks=132、cards=132、requirements=91、tests=108、pages=30；含 017 additive-only 守卫 |
| I5 | `python3 tests/test_schema_invariants.py` | **0** | **26 PASS 行**（2 accept + 23 reject + 1 additive-only）；`foreign_key_check []` |
| I6 | `python3 tests/test_doc_encoding.py` | **0** | UTF-8 严格解码 2968 文件，跳过 366 二进制 |
| I7 | `python3 tests/test_task_readiness.py` | **0** | total=132、spec_ready=132、lifecycle_ready=9、claimed=1、completed=16、in_refinement=106 |
| I8 | `python3 tests/test_client_validation_contracts.py` | **0** | tasks=132、acceptance_criteria=373、scenarios=373、verification_methods=6、iterations=11、sessions=10；`:39` 断言 TC-105/106/109 ∈ `task.test_ids` |
| I9 | `python3 scripts/ci_plan_sync.py` | **0** | PASS：17 steps 与 `ci.yml` 镜像一致、`cargo.lock` digest 当前 |
| I10 | `python3 tests/test_ci_plan_sync_guard.py` | **0** | PASS：6 类反向守卫（伪装 setup、错误 setup 名、continue-on-error、`if:false`、CLI flags typo、双边删步）全部被拒 |
| I11 | `cd docs && sha256sum -c SHA256SUMS.txt` | **0** | **828/828 `OK`**，0 mismatch（日志中 "failed" 仅为夹具文件名） |
| I12 | TEP jsonschema（下方 here-doc） | **0** | 2 文件 valid、0 errors；`Draft202012Validator.check_schema` 通过 |

环境说明：I1/I2 在**未先执行 CI 的 `pnpm install --frozen-lockfile`** 时曾 exit 1（缺 `src/node_modules`）；按 CI 顺序完成 I0b 后复跑均为 exit 0。此为前置依赖，不是源码缺陷；判据采用复跑结果。

I12 命令（原样执行，未写入仓库）：

```bash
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
    print(f'{t}: valid')
PY
```

TEP 元数据：`schema_version: 2`、`task_spec_sha256: 88665a5961db90b800bda4728f7a392f5cd0f3bebea02926dad9018343275b17`（等于冻结计划提交 `933fb4f9` 处任务卡 git blob 摘要，非当前工作树字节）。

**G-INT 判定：PASS**（I1–I12 全 exit 0；契约 additive-only、bridge 委托、CI 镜像、文档摘要与 TEP schema 在本 Head 一致）。

---

## 3. 变异 / 负向探针（证明测试会 RED）

方法：用 `rsync` 将源码 + Cargo 构建缓存复制到 `/tmp/qa3_mut`（排除原 `.git`，随后 `git init` + 空提交以满足 `build.rs` 的 `git rev-parse HEAD`）；**仅在副本内**改写 `crates/maestro-daemon/src/supervisor.rs`。每个探针后从 `/tmp/qa3_supervisor.pristine` 还原；结束 `cmp` 确认副本 == pristine 且 == 原 worktree 文件。日志：`/tmp/qa3_M{1,2,3,4}.log`。

| 探针 | 变异（仅 /tmp 副本） | 精确命令（cwd `/tmp/qa3_mut`） | Exit | RED 证据 |
|---|---|---|---|---|
| M1 | `instance_decision()` 首行 `return Ok(InstanceDecision::StartNew);`（单实例判定恒定化） | `cd src-tauri && cargo test -p maestro-daemon tc003_instance_decision_already_running_is_real_and_conflict_fails_closed` | **101** | `FAILED`；`supervisor.rs:2422` `left: StartNew` / `right: AlreadyRunning { instance_id: "inst-003-live" }`；0 passed / 1 failed / 24 filtered |
| M2 | `os_lock::try_lock` 的 `Acquired/Contended/Failed` 三分支统一 no-op（flock 获取/仲裁禁用） | `cargo test --manifest-path src-tauri/desktop/Cargo.toml --test supervisor_live tc001_cross_process_instance_lock_single_owner_and_publication` | **101** | `FAILED`；`supervisor_live.rs:293` `loser must report stable lock failure: … reason=runtime_publish_failed`；0 passed / 1 failed / 3 filtered（1.12s） |
| M3 | `InstanceLock::acquire` 中 `match read_publication(dir, cid)` 整块替换为 `let _ = read_publication(dir, cid);`（publication 交叉校验禁用） | `cd src-tauri && cargo test -p maestro-daemon tc042_stale_lock_recovery_has_single_winner_and_fails_closed` | **101** | `FAILED`；`supervisor.rs:2891` `cross-source mismatch: InstanceLock { … instance_id: "inst-042-other" … }`（本应 `INSTANCE_LOCK_CORRUPT`）；0 passed / 1 failed / 24 filtered |
| M4 | `read_crash_evidence()` 首行恒定返回 `CrashEvidence{reason: Ok, detected:false, None…}`（崩溃证据恒定化） | `cd src-tauri && cargo test -p maestro-daemon tc003_read_crash_evidence_distinguishes_all_five_reasons` | **101** | `FAILED`；`supervisor.rs:2542` `left: Ok` / `right: NoRuntimeFile`；0 passed / 1 failed / 24 filtered |

还原后正向对照：`cd /tmp/qa3_mut/src-tauri && cargo test -p maestro-daemon tc003_instance_decision_already_running_is_real_and_conflict_fails_closed` → exit **0**，1 passed / 0 failed。`RESTORE_OK copy==pristine`、`ORIGINAL_UNTOUCHED copy==worktree` 均输出；原 worktree tracked diff 为空。

**结论：4/4 探针按预期 RED（exit 101）**，证明单实例决策、OS flock 争锁、publication 交叉校验、崩溃证据判定均为真实逻辑且现有测试具备检出能力。

---

## 4. TC 映射核验（TC-025 / 034 / 042 / 105 / 106 / 109）

依据 TEP `TASK-EXECUTION-PLAN.yaml:126`、`:198-223` 与 `docs/tasks/cards/TASK-I1.1-003.md:13`。

| TC | 覆盖位置（当前 Head）与证据 | 本闸结果 | 闸门 |
|---|---|---|---|
| TC-025 | `supervisor.rs:1986`（真实 publication + JSON-RPC 字段）、`:2401`（冲突 fail-closed）、`:2784`（真实 daemon 进程）；`desktop/src/bridge.rs:230`；`desktop/tests/supervisor_live.rs:86`、`:226`、`:352`；M1 + M2 RED | **PASS** | G-AUTO + G-INT |
| TC-034 | `maestro-application/src/lib.rs:296` `tc034_cancel_releases_a_lease_only_for_the_matching_owner`；`supervisor.rs:2845` `tc034_instance_lock_release_requires_matching_owner`、`:2526` 崩溃证据边界；M4 RED | **PASS** | G-AUTO + G-INT |
| TC-042 | `maestro-application/src/lib.rs:321` `tc042_daemon_restart_never_preempts_a_live_foreign_owner`；`supervisor.rs:2889` `tc042_stale_lock_recovery_has_single_winner_and_fails_closed`；M3 RED | **PASS** | G-AUTO + G-INT |
| TC-105 | 本闸覆盖：`desktop/src/daemon.rs:974/994/1041/1086` 四项 `tc105_*` 单元；`tests/test_client_validation_contracts.py:39` 契约断言。**真实 GUI 三场景归 G-CLIENT / client_operation_verifier 所有**，本次未执行 | **PASS（本闸单元/契约范围）；真实客户端场景 NOT_TESTED（G-CLIENT）** | G-AUTO + G-INT（部分）；G-CLIENT（未执行，显式标注） |
| TC-106 | `supervisor.rs:2087` `tc106_repeated_shutdown_is_idempotent_and_stable`、`:2727` 无第二 exit；`desktop/src/client.rs:746/762`、`desktop/src/lib.rs:588`、`desktop/src/db.rs:2358/2382`；`supervisor_live.rs:86/226`；`test_client_validation_contracts.py:39` | **PASS** | G-AUTO + G-INT |
| TC-109 | `desktop/src/client.rs:778/792/875`、`desktop/src/daemon.rs:1169/1187/1221/1338`、`desktop/src/db.rs:2537/2564/2599/2701/2721`；`tests/test_schema_invariants.py`（26 PASS + FK）、`tests/test_document_contracts.py`、`test_client_validation_contracts.py:39/:67-80`；I11 摘要、I12 TEP schema | **PASS** | G-AUTO + G-INT |

说明：字面 `tc025/tc034/tc042/tc105/tc106/tc109` 测试函数均存在，映射按函数名 + 行为直接命中；TC-105 的真实 GUI 部分不冒充 G-AUTO/G-INT 证据。

---

## 5. 发现（Findings）

- **F-01（Info / 范围）**：TC-105 真实 GUI 三场景属 G-CLIENT，本委托仅 G-AUTO + G-INT，故显式 `NOT_TESTED`，非缺陷。
- **F-02（Info / 环境）**：I1/I2 需 CI 的 `pnpm install --frozen-lockfile` 前置；补齐后全绿，非源码回归。
- **F-03（Info / 构建）**：A4 与 M2 依赖 gitignored 的 `src/dist/web/` 与 `build.rs` 的 git HEAD；原 worktree 与 /tmp 副本均满足。

无 High / Medium 严重度发现。

---

## 6. 闸门判定与结论

| Gate | 判定 | 证据 |
|---|---|---|
| **G-AUTO** | **PASS** | §1 A1–A4 全 exit 0（109 + 62 tests）；§3 M1–M4 全 RED（exit 101），还原后正向对照 exit 0 |
| **G-INT** | **PASS** | §2 I1–I12 全 exit 0；828/828 文档摘要 OK；2 份 TEP jsonschema valid；TC-105 G-CLIENT 部分显式 NOT_TESTED |

在 PR #83 Head `f029a979e5297e122f38015f02db63d71536e3be` 上，**G-AUTO 与 G-INT 均 PASS**。全部委托指定命令及 CI Python 守卫复跑为绿，4 个变异探针全部按预期 RED；TC-025/034/042/106/109 PASS，TC-105 本闸单元/契约 PASS 且真实客户端场景显式 NOT_TESTED。旧 Round-1/Round-2 证据在本 Head 作废，本报告为当前 Head 的独立重跑。验证全程未修改源码、未 commit、未 merge。
