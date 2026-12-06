# FIX-LOG — TASK-I1.1-001

本文件按 `TASK-EXECUTION-PLAN.yaml` 的 `WP-004.output_contract` 记录修复循环：问题来源、修复、新 Head SHA、全量重验命令与结果。

> **边界声明**：本文件是**实现者视角的修复记录**，不是验证结论。CR / QA / 客户端操作门必须由独立角色在新 Head SHA 上重跑；本文件中的任何"通过"字样仅指实现者自测命令退出码为 0，不构成 Gate 通过。

## Round 1 — 2026-12-06

### 1. 问题来源（均为独立角色产出，非实现者自测）

| 来源 | Run ID | 对象 SHA | 结论 |
|---|---|---|---|
| 独立 Code Reviewer | `CR-I1.1-001-20261206T113124Z` | `b6c506e` | `CHANGES_REQUESTED`：1 BLOCKER + 6 MAJOR + 6 MINOR + 3 NIT |
| 独立 QA Verifier | `QA-I1.1-001-20261206T113124Z` | `b6c506e` | `FAIL`：AC-01 FAIL、AC-02 FAIL（远端 Actions run `47643398943` 实测 `conclusion=failure`） |

原始报告已归档：

- `evidence/reviews/CR-I1.1-001-20261206T113124Z/report.md`
- `evidence/qa/QA-I1.1-001-20261206T113124Z/report.md`

### 2. 修复提交

| 提交 | 内容 |
|---|---|
| `fca6910` | F-01..F-11：摘要重算、`BUILD.md` 序列可用性、`maestro-adapters` 路径校验、`MAX_CONCURRENT_RUNS` 4→3、`ci_plan_sync` 静默跳过、TC-045 NOTICE + `check_licenses.py`、迁移门禁边界、`lint_sql` 覆盖面、IPC 契约方法名、`pull_request.paths` 过滤 |
| `a901e09` | `ci-run.json` 在 `fca6910` 干净树生成；`evidence/result.json` 保持 `NOT_TESTED`、`tested_commit_sha=fca6910`；摘要重算 |
| `7436c58` | 干净副本实跑发现虚拟 workspace 下 `cargo fmt` 需 `--all`，`BUILD.md` 单行更正 + 摘要重算 |

### 3. 逐项状态

| ID | 来源 | 状态 | 处理 |
|---|---|---|---|
| F-01 | B-01（BLOCKER） | FIXED | 重算 `SHA256SUMS.txt`；`shasum -a 256 -c` 现全 OK |
| F-02 | M-05 | FIXED | `tests/requirements.txt` 路径、补 `pip install`、去掉 `cd docs`；干净副本全序列实跑 |
| F-03 | M-01 | FIXED | `trim()` + 双分隔符切段 + 盘符/UNC/`%` 拒绝；新增负例单测 |
| F-04 | M-02 | FIXED | 改 3，注释引用 `docs/05_系统总体架构.md:80` |
| F-05 | M-03 | FIXED | `continue-on-error`/`if` 检测提前；`setup:` 前缀改精确白名单；加守卫自测 `tests/test_ci_plan_sync_guard.py` |
| F-06 | M-04 | FIXED | 新增 `docs/NOTICE` + `docs/scripts/check_licenses.py` + CI 步骤；`@types/node` 更正为 MIT |
| F-07 | m-02 | FIXED | 注释改为"checksum 非空即登记，内容比对属 005"；空清单/版本 0/`+001` 全部拒绝 |
| F-08 | m-03 | FIXED | 扫描范围加 `migrations/*.sql`；规则 3 改按语句块判定 |
| F-09 | m-01 | FIXED | 改用契约名 `cli.healthCheck` / `system.getVersion` |
| F-10 | m-05 | FIXED | `paths` 补 `docs/docs/**`、`docs/contracts/**`、`docs/migrations/**`、`docs/*.md` |
| F-11 | QA D-04 | FIXED | 计划 `WP-002.acceptance_criteria` 更正为「`ci.yml` + `README.md`」 |
| F-12 | n-01 | FIXED（提交顺序有偏差） | `tested_commit_sha=fca6910`；偏差说明见下节 |
| F-13 | n-03 | FIXED | 计数按 crate 顺序重写；真实总数 **43**（非 31） |

### 4. 已知偏差（主动披露）

1. **F-12 的提交拆分顺序偏离任务书**：任务书要求"第一次提交不含 `SHA256SUMS.txt` 重算"，但实跑发现该树若无重算则 `sha256sum -c` 必红、`run_ci_plan.py` 无法 17/17，故第一次提交即带上摘要重算。`tested_commit_sha=fca6910` 仍准确对应该次提交的代码树，但 evidence 文件本身在其后的 `a901e09`/`7436c58` 中加入。
2. **第三次提交 `7436c58` 属计划外**：干净副本首次实跑暴露 `cargo fmt` 在虚拟 workspace 下需要 `--all`，属 `fca6910` 的文档缺陷，故追加一次文档提交。三次提交代码树等价于 `fca6910`（`7436c58` 只改 `BUILD.md` 一行）。
3. **未处理项（CR 标为非阻塞，已登记不隐藏）**：
   - `m-04`：7 个 crate 之间没有任何 `path` 依赖边，"依赖方向单向"当前是空成立。建议 `TASK-I1.1-002` 接线时补边 + 反向边守卫。
   - `m-06`：GitHub Actions 的 `uses:` 仍为可变 tag，未固定到 commit SHA，交 G-SEC 判定。

### 5. 修复后自测（`7436c58`，实现者自测，**不构成 Gate 通过**）

| 命令 | 退出码 | 观测 |
|---|---|---|
| `cargo fmt --all --check`（`src-tauri/`） | 0 | 无输出 |
| `cargo clippy --all-targets -- -D warnings` | 0 | 零警告 |
| `cargo test --workspace` | 0 | **43 个测试**（原 31 + F-03/F-07 新增 12） |
| `pnpm install --frozen-lockfile` / `typecheck` / `test` | 0 / 0 / 0 | 5 个测试通过 |
| `python3 scripts/run_ci_plan.py --keep-going` | 0 | **17/17** 步与 `expected_exit` 一致 |
| `python3 scripts/ci_plan_sync.py` | 0 | 17 步镜像一致 |
| `python3 scripts/check_toolchain.py` | 0 | 5 项固定工具 + 7 个 member |
| `python3 scripts/check_licenses.py` | 0 | 白名单内，Rust 零第三方 |
| `python3 scripts/lint_sql.py` | 0 | 6 个 SQL 文件 |
| `shasum -a 256 -c SHA256SUMS.txt` | 0 | 全 OK |
| `tests/test_*.py`（18 个） | 17×0 + `test_project_launch_gates`=1 | 该 1 项因本机 gitignored 的 `docs/.maestro/local-worker.yaml` 存在而失败（干净 clone 中为 0），属环境副作用，**不是"豁免通过"** |
| 干净 `git archive HEAD` 副本全序列 | 全 0 | fmt / clippy / 43 测试 / pnpm / 5 测试 / venv / shasum |

### 6. 下一步（不由实现者执行）

1. 在最终 Head（见「Round 2 §2.2」的提交表）上重跑 **独立 CR** 与 **独立 QA**。
2. 在**同一 SHA** 上执行 `G-CLIENT` 两条 `client_regression_smoke` 场景（`CLIENT-TASK-I1.1-001-01/02`）。
3. 执行 `G-SEC`。
4. 全部通过后，才由主分支状态 PR 写 `completion` 并把 `tasks.yaml` 的 `status` 由 `claimed` 改为 `completed`。

## Round 2 — 2026-12-06

### 2.1 问题来源（第二轮独立角色产出）

| 来源 | Run ID | 对象 SHA | 结论 |
|---|---|---|---|
| 独立 Code Reviewer（round 2） | `CR2-I1.1-001-20261206T121059Z` | `81c1beb` | `CHANGES_REQUESTED`：1 MAJOR（N-01，阻塞合并）+ 4 MINOR + 4 NIT；round 1 的 1 BLOCKER + 6 MAJOR 全部复核为已修 |
| 独立 QA Verifier（round 2） | `QA2-I1.1-001-20261206T120542Z` | `81c1beb` | AC-01 / AC-02 均 `PASS`；缺陷 D2-01..D2-04（Minor）+ R-01（残余风险）+ I-01（Info） |

两份报告原件在仓库外（`/tmp/maestro-verif/`），本文件只登记其编号与结论；**它们不是本文件的证据**，复核须读原件或由下一轮独立角色重跑。

### 2.2 修复提交

| 提交 | 内容 |
|---|---|
| `71b2008` | 归档 round 1 的 CR/QA 报告；新增 `PCR-I1.1-001-001`（D-K9 计划变更）；更正 ledger 中三处不实表述 |
| `efa42f3` | `run_ci_plan.py` 的 `--tested-commit` 缺省回落到 `git HEAD`，去掉 artifact 里的 null |
| `81c1beb` | 在 `efa42f3` 干净树上重生成 `ci-run.json`（17/17），`tested_commit` 指向该树 |
| `1db3d2e` | Round 2 修复：N-01（`result.json` 被测树改为 `efa42f3` 并删掉两句不实表述）、N-04（`ci.yml` `paths` 补 3 条）、N-05/D2-03（artifact 增 `worktree_clean`/`dirty_paths` 等字段 + 脏树告警；`.gitignore` 补 `.venv/`）、N-06（PCR 补批准载体）、N-07（setup 白名单加安装器命令前缀断言 + 负例）、N-08（summary 口径统一为 37 分 40 秒、删掉已失效的待办；`ci.yml` 注释改真实用法）、D2-01（`ci_plan_sync.py` 加 argparse，未知参数 exit 2，实现 `--check`）；重算 `SHA256SUMS.txt` |
| 第二次提交（即本文件所在提交） | 把 `result.json` 的 `tested_commit_sha` 改为本轮 17/17 实测所在树 `1db3d2e`；重生成 `ci-run.json`（`worktree_clean: true`）；补本 Round 2 记录；重算 `SHA256SUMS.txt`。**其 SHA 因自引用不写死，`git rev-parse HEAD` 即为最终 Head** |

`a8e04da` 是 Round 2 记录所在的第二次提交（当时的分支 Head）。**此后已有 Round 3 提交**（见下节），
故本句不再代表最终 Head；当前分支 Head 一律以 `git log -1 --format=%H` 为准。

### 2.3 逐项状态

| ID | 来源 | 状态 | 处理 |
|---|---|---|---|
| N-01 | CR2（MAJOR，阻塞） | FIXED | `result.json:5` 现为 `1db3d2e…`（= 本轮 17/17 实测树），`ci-run.json:4` 与之一致；`:6` 改为如实说明历史链（`fca6910` 的树差 `BUILD.md`/`run_ci_plan.py` 两文件，`efa42f3` 是 round 1 的最终被测树），不再出现“同一 SHA/完全一致” |
| N-02 | CR2（MINOR） | FIXED | 本 Round 2 节 + §6 的“重跑轮次”改为指向最终 Head |
| N-03 | CR2（MINOR） | FIXED | `summary.md` §6.7 改为“已由 `PCR-I1.1-001-001` 与 `71b2008` 更正”，与 §6.6 一致 |
| N-04 | CR2（MINOR） | FIXED | `ci.yml` `paths` 补 `docs/NOTICE`、`docs/SHA256SUMS.txt`、`docs/FILE_INDEX.txt`；job/step 数未变，`ci_plan_sync.py` 仍 PASS（17 步） |
| N-05 | CR2（MINOR） | FIXED | `run_ci_plan.py` artifact 增 `worktree_clean`、`dirty_paths`（≤20 条）、`worktree_describe`、`worktree_status_source`；脏树时 stdout 打 `[WARN]` 块并在取 `git HEAD` 回落时二次告警。字段只增不删 |
| N-06 | CR2（NIT） | FIXED | `PCR-001` 表格新增“批准记录载体：`iterations/I1.1-session.md` 的「执行期计划变更（D2，已批准）」节”，未使用“签字/签章”措辞 |
| N-07 | CR2（NIT） | FIXED | `SETUP_COMMAND_PREFIXES`：`setup: front-end dependencies` 必须以 `pnpm install` 开头、`setup: python deps` 必须以 `python3 -m pip install` 开头；自测补负例（同名但跑 `cargo test` → FAIL），并补 CLI 两条（`--chekc`→2、`--check`→0） |
| N-08 | CR2（NIT） | FIXED（`--check` 采用“实现该参数”而非删除文档写法） | `summary.md:24` 与 §7 统一为“37 分 40 秒后因 rustfmt 组件冲突失败（`detected conflict: 'bin/cargo-fmt'`）”，并保留“失败原因不是单纯网络慢”；`ci.yml:9` 注释改为 `docs/scripts/ci_plan_sync.py`。计划 `D-04` 等处的 `--check` 写法**保留**，因为本轮已真正实现该参数（改冻结计划需再审一次 D2） |
| D2-01 | QA2（Minor） | FIXED | 同上：`argparse` 严格解析，未知参数 exit 2；`--check` 已实现（等价于无参） |
| D2-03 | QA2（Minor） | FIXED | `docs/.gitignore` 补 `.venv/`（与 N-05 同一处，改一次） |
| D2-02 | QA2（Minor，环境） | **DEFERRED（如实登记）** | 文档守卫扫描未跟踪构建产物：**干净 `git archive` 副本 17/17；工作树存在 Harness 构建产物时 2 步失败（`test_document_contracts`、`test_doc_encoding`），属环境**。本轮不修守卫逻辑，也不改测试 |
| D2-04 | QA2（Minor） | FIXED | 与 N-03 同一处（`summary.md` §6.7） |
| m-04 | CR1（MINOR，非阻塞） | DEFERRED | 7 个 crate 间无 `path` 依赖边，交 `TASK-I1.1-002`；不得据此声称“分层已论证” |
| m-06 | CR1（MINOR，非阻塞） | DEFERRED | Actions `uses:` 未固定到 commit SHA，交 `G-SEC`；不得据此声称“供应链已固定” |
| R-01 | QA2（Info，残余风险） | 已登记（未闭合） | 已知绕过面：**同时**把某个检查步从 `ci.yml` 与 `ci-plan.json` 删除（或把该步改成真正的安装命令）可让 `ci_plan_sync` 仍 PASS——脚本只校验两文件一致，不校验固定步数/固定命令清单。N-07 已堵住“同名 setup 跑检查命令”的窄缝，但“双文件协同删除”仍是残余风险 |

### 2.4 本轮自测（实现者自测，**不构成 Gate 通过**）

| 命令 | 工作树 / 副本 | 退出码 | 观测 |
|---|---|---|---|
| `python3 docs/scripts/run_ci_plan.py --keep-going`（干净 `git archive HEAD` 副本，先按 CI 的 setup 步骤 `pnpm install --frozen-lockfile`） | `/tmp/ci-clean`（`1db3d2e`） | 0 | **17/17** |
| 同上，在 `1db3d2e` 的干净 `git worktree` 上、写 artifact | `/tmp/ci-wt-1db3d2e` | 0 | **17/17**，artifact `worktree_clean: true`、`dirty_paths: []`、`worktree_describe: 1db3d2e` |
| `python3 docs/scripts/ci_plan_sync.py` / `--check` / `--chekc` | 工作树 | 0 / 0 / **2** | 17 步镜像一致；未知参数 exit 2 |
| `python3 docs/tests/test_ci_plan_sync_guard.py` | 工作树 | 0 | 7 条 fixture（含新增同名换命令负例与 2 条 CLI）全过 |
| `shasum -a 256 -c SHA256SUMS.txt`（`docs/`） | 工作树 | 0 | 318/318 `: OK`（`1db3d2e` 树上的实测值；Round 3 后因新增 1 个 README 为 320/320） |

### 2.5 本轮已知偏差与限制（主动披露）

1. **冷副本直接跑第 1 步会失败**：`ci-plan.json` 第 1 步是 `check_toolchain.py`，它断言 `src/node_modules` 里已装 `typescript`；而 17 步不含 `setup: front-end dependencies`（CI 的 `toolchain` job 是先跑该 setup 再跑 `check_toolchain`）。故在一个全新 `git archive` 副本上**直接**跑 `run_ci_plan.py` 会得 16/17，先执行与 CI 相同的 setup（`cd docs/src && pnpm install --frozen-lockfile`）后为 17/17。本次记录采用后者，并在报告里登记为待下一轮裁定的观察项（未改任何守卫或 plan 顺序）。
2. **`ci-run.json` 的 `tested_commit` 与本记录所在提交不同**：artifact 记录的是 `1db3d2e`（17/17 实测所在树）；本记录与 `result.json` 的最终字段在其后的第二次提交里改指该树，两者一致（N-01 的核心要求）。
3. **D2-02 未修**：见 §2.3。工作树内 2 步失败纯属本机 spike 构建产物，`spikes/` 本轮未改动、未删除。

## Round 3 — 2026-12-06

### 3.1 问题来源（第三轮独立复审）

| 来源 | Run ID | 对象 SHA | 结论 |
|---|---|---|---|
| 独立 Code Reviewer（round 3） | `CR3-I1.1-001-20261206T132434Z` | `8d2d961` | `CHANGES_REQUESTED`：1 MAJOR（`R3-01`，阻塞合并）+ 5 MINOR（`R3-02`..`R3-06`）+ 2 NIT（`R3-07`、`R3-08`）；round 2 的 N-01 被判**已修**，N-02..N-08 逐条复核 |
| 独立 QA Verifier（round 3） | `QA3-I1.1-001-qa3-20261206-212201` | `8d2d961` | **`PASS`**：AC-01 `PASS`（干净副本按 BUILD.md 全序列 exit 0，Rust 43 / TS 5 / 320-319 校验和全 OK）、AC-02 `PASS`（远端 run `47654487579` 6/6 success）；`G-CLIENT` 记 `NOT_TESTED`（非本角色职权）；遗留 `D-QA3-01`（Low，artifact 陈旧）。**本轮补登**：此前 Round 3 只登记 CR3，而 `summary.md` 的两门 PASS 与 `session.md` 的客户端段都以 QA3 为依据，缺此行使台账自述与实际不符（QA4-06） |

报告原件在仓库外：CR3 见 `/tmp/maestro-verif/CR3-I1.1-001-20261206T132434Z/report.md`，
QA3 见 `/tmp/maestro-verif/QA3-I1.1-001-qa3-20261206-212201/report.md`。本文件只登记编号与结论；
**它们不是本文件的证据**，复核须读原件或由下一轮独立角色重跑。

> 未入库说明：CR3 / QA3 的 `report.md` 与日志留在 `/tmp`，**没有**进入仓库。因此任何人
> "依据 FIX-LOG 复核"实际只能复核编号与结论，不能复核逐条证据。要把它们变成可核验证据，
> 须另开一次入库动作（涉及 `FILE_INDEX`/`SHA256SUMS` 范围声明），本轮不做。

### 3.2 上一轮的 `8d2d961`（此前漏记，此处补登）

| 提交 | 内容 |
|---|---|
| `8d2d961` | 应用 `PCR-I1.1-001-002`（D-07 / 卡片 D-K10）：改写两条场景的 `ui_steps`/`expected_result`/`failure_or_recovery`、补 `mode_rationale` 边界段、计划 `decision_briefs` 增 `D-07`；修正 `tests/test_doc_encoding.py`（按后缀跳过二进制载荷）与 `tests/test_document_contracts.py`（不扫非作者目录）的扫描范围；归档 4 张边界观察截图到 `evidence/runs/VERIF-I1.1-001-01/screens/` |

**该提交的问题（即 `R3-01`）**：它改了 17 步的执行体与输入（两个守卫脚本、任务卡、新增 PCR），却**没有重生成
`evidence/ci-run.json`**，artifact 仍停在 `1db3d2e`；同时 `result.json` 的 note 仍称"最终 Head 与 `1db3d2e`
仅差 4 个证据/清单文件""17 步的输入两者相同"——实测 `1db3d2e..8d2d961` 差 16 个文件，该表述为假。本轮修此两处。

### 3.3 本轮修复提交

| 提交 | 内容 |
|---|---|
| `e90908b` | `R3-02`（计划 `WP-003` 的 `objective`/`scope[1]` 改为 PCR-002 后的真实流程）、`R3-03`（两份 manifest 的 `mode_rationale` 不再称界面展示 Cargo.lock 摘要；`expected_result` 增 `cargo-lock.sha256` 与 `src-tauri/Cargo.lock` 一致、由 `ci_plan_sync.py` 断言）、`R3-04`（`evidence/runs/VERIF-I1.1-001-01/README.md` + `PCR-002` §2 引用 4 张截图）、`R3-07`（守卫注释与后缀清单收窄、非作者目录排除锚定到作者根之下）；`FILE_INDEX.txt` 318→319 条，`SHA256SUMS.txt` 重算 |
| 第二次提交（**本文件所在提交**） | `R3-01`：`ci-run.json` 在 `e90908b` 的干净 `git worktree` 上重生成（17/17，`worktree_clean: true`，`worktree_describe: e90908b`）；`result.json` 的 `tested_commit_sha` 与 note 改为 `e90908b` 并删除被 diff 证伪的两句；`R3-05`：本 Round 3 节与前文 `:101` 的"最终 Head"表述；`SHA256SUMS.txt` 重算。**其 SHA 因自引用不写死** |

> **当时的 Head**（Round 3 结束时）= 上表的第二次提交 = `e90908b` 之后那一个；**不是**当前 Head——
> 当前 Head 请跑 `git log -1 --format=%H`，Round 4 已在其后又产生多个提交（见 §4.2）。
> 第二次提交相对 `e90908b` **只改 4 个证据/记录路径**
> （`ci-run.json`、`result.json`、`FIX-LOG.md`、`SHA256SUMS.txt`），不含 17 步的执行体、计划文件或任何资产；
> 该差异由本轮 fix 报告的 `git diff --name-status` 实测记录（仓库外 `/tmp/maestro-verif/FIX3-I1.1-001-*/report.md`）。

### 3.4 逐项状态

| ID | 来源 | 状态 | 处理 |
|---|---|---|---|
| `R3-01` | CR3（MAJOR，阻塞） | FIXED | 在 `e90908b` 干净 worktree 上重生成 `ci-run.json`（17/17、`worktree_clean: true`）；`result.json` 的 `tested_commit_sha`=`e90908b` 且与 artifact 一致；删除"仅差 4 个文件""输入相同"两句，改为逐条历史链 + "两轮不可混用" |
| `R3-02` | CR3（MINOR） | FIXED | `TASK-EXECUTION-PLAN.yaml` 的 `WP-003.objective` 去掉"与 Harness 展示的清单逐项比对"；`scope[1]` 改为"载入 manifest 核 2 行 → Diagnostics 核 Daemon 与 heartbeat → 点 Run 逐字记录 `ADAPTER_UNAVAILABLE` → 从仓库直读三件工件并由 verifier 独立复现命令"，并写明不得把"面板无工件"判 FAIL；schema 复校 0 errors |
| `R3-03` | CR3（MINOR） | FIXED（取"写进 `expected_result`"方案） | 两份文件的 `mode_rationale` 改为"verifier 从仓库直读清单与 `cargo-lock.sha256`，一致性由 `ci_plan_sync.py` 断言"；两份 `expected_result` 同句补入 `cargo-lock.sha256` 与 `src-tauri/Cargo.lock` 一致的断言，口径一致 |
| `R3-04` | CR3（MINOR） | FIXED | 新增 `evidence/runs/VERIF-I1.1-001-01/README.md`：写明这是 PCR-002 在树 `a8e04da`（`Build 0.1.0 (a8e04da)`）上的边界观察证据、**不是**客户端验证结论、两场景仍 `NOT_TESTED`、Head 证据须由独立 verifier 另存，并逐图登记 sha256；`PCR-002` §2 以相对路径引用 4 张图；README 入册（`FILE_INDEX`/`SHA256SUMS`），4 张 PNG 仍按声明不入册 |
| `R3-05` | CR3（MINOR） | FIXED | 补本节（含 `8d2d961` 与未重生成 artifact 的事实）；`:100-101`（原 `:56`）"最终 Head = 第二次提交"改为"`a8e04da` 是当时 Head，此后已有 Round 3，当前 Head 以 `git log` 为准" |
| `R3-06` | CR3（MINOR） | **未做（如实登记）** | `ADAPTER_UNAVAILABLE` 的机器断言属新建校验逻辑，交下一轮或由 CR 裁定，本轮不实现；现状仍是"程序性约束 + 人审" |
| `R3-07` | CR3（NIT） | FIXED | `test_doc_encoding.py:3-14` 注释同时说明"非作者二进制载荷按后缀跳过"，后缀清单去掉 `.pdf`/`.zip`（实测仓库 0 个被跟踪的 pdf/zip）；`test_document_contracts.py` 的排除改为"仅当路径不在声明作者根之下"才跳过（实测被跟踪 md 中 0 个落在被排除目录名下，判定不变） |
| `R3-08` | CR3（NIT） | **未做（如实登记）** | 把 plan schema 校验接进 CI（17→18 步）属计划变更，走 D2，本轮不做；本轮只手工复校 schema 0 errors |

### 3.5 本轮自测（实现者自测，**不构成 Gate 通过**）

干净副本 = `/tmp/fix3-clean`（`git worktree add --detach e90908b`，`git status --porcelain` 为空）。

| 命令 | 工作树 / 副本 | 退出码 | 观测 |
|---|---|---|---|
| `cargo fmt --all --check` | 副本 `docs/src-tauri` | 0 | 无输出 |
| `cargo clippy --all-targets -- -D warnings` | 副本 `docs/src-tauri` | 0 | 零警告 |
| `cargo test --workspace` | 副本 `docs/src-tauri` | 0 | **43 个测试通过**（14 个 `test result:` 段合计） |
| `pnpm --dir src install --frozen-lockfile` / `typecheck` / `test` | 副本 `docs/` | 0 / 0 / 0 | node:test **5 pass / 0 fail** |
| `python3 docs/scripts/run_ci_plan.py --keep-going --tested-commit e90908b` | 副本 | 0 | **17/17**；artifact `worktree_clean: true`、`dirty_paths: []`、`worktree_describe: e90908b` |
| `python3 docs/tests/test_*.py`（18 个） | 副本 | 18×0 | `test_project_launch_gates` 在干净副本为 0 |
| 同上（18 个） | 工作树 | 17×0 + 1×1 | 唯一失败仍是 `test_project_launch_gates`（本机 gitignored 的 `docs/.maestro/local-worker.yaml`），环境副作用，非豁免 |
| `shasum -a 256 -c SHA256SUMS.txt` | 副本 / 工作树 | 0 / 0 | **320/320 `: OK`** |
| `scripts/ci_plan_sync.py` / `check_toolchain.py` / `check_licenses.py` / `lint_sql.py` | 副本 | 0 / 0 / 0 / 0 | 17 步镜像；5 工具 + 7 成员；Rust 0 第三方 + 3 个 node 包；6 个 SQL |
| `jsonschema` 校验 `TASK-EXECUTION-PLAN.yaml` | 工作树 | 0 | **0 errors**（顶层 `additionalProperties: false` 未被破坏） |
| `python3 docs/tests/test_doc_encoding.py` | 副本 | 0 | `1535 files … skipped 4 binary payload(s) by suffix`（恰为 4 张已提交 PNG） |
| `python3 docs/tests/test_document_contracts.py` | 副本 | 0 | `commands=139 … cards=129 pages=30` |

### 3.6 本轮已知偏差与限制（主动披露）

1. **本 Round 3 节写在第二次提交而非第一次**：因为它必须引用第一次提交 `e90908b` 的 SHA，而第一次提交时该 SHA 还不存在。
   因此 `FIX-LOG.md` 与 `result.json` 属第二次提交；两者都是守卫脚本的**只读扫描对象**（`test_doc_encoding` 只校验 UTF-8、
   `test_document_contracts` 只校验 md 链接），其内容变化不改变任何步骤的判定条件，且本轮已在最终树上复跑两条守卫为 0。
2. **`R3-06`/`R3-08` 未做**：见 §3.4，均如实登记，不得据此声称"`ADAPTER_UNAVAILABLE` 已有机器约束"或"plan schema 已进 CI"。
3. ~~**未观测远端 Actions**：D-3 仍 DEFERRED；`ci-run.json` 是本地干净副本复现，不是 GitHub Actions 运行结果。~~
   **更正（Round 4）**：该表述与事实不符，远端一直在真实运行。Round 3 对应的 `8d2d961` 上
   run `47654487579` 为 `success` 6/6（QA3 已实测记录）。仍成立的部分只有一句：
   `ci-run.json` 是本地干净副本复现，**不得**替代远端 run 作为 AC-02 的证据。
4. **本轮未改 `docs/spikes/`**，工作树里的 spike 构建产物（`node_modules`/`icons`/`target`，gitignored）未删、未 add。
5. **本文件不含任何 Gate 结论**（此句在 Round 3 时点为真，现按 CR4 `R4-04` 更正为当时的快照，不再声称"仍"）：
   Round 3 当时 `result.json` 的 `status` 为 `NOT_TESTED`、`gate_results.real_client_operation` 为 `NOT_TESTED`；
   此后 `c9347a6` 依 VERIF-02 把它改成 `PASS`（`8e72f3d`），`c6360e3` 又按 fail-closed 把整体收回到 `NOT_TESTED`。
   **当前值一律以 `result.json` 为准，本文件不复述。**
   `tasks.yaml` 的 `status`/`claim`/`completion` 在 Round 1..4 全程零改动。

## Round 4 — 2026-12-06

### 4.1 问题来源（第四轮独立角色产出）

| 来源 | Run ID | 对象 SHA | 结论 |
|---|---|---|---|
| 独立 Security Reviewer（G-SEC） | `SEC-I1.1-001-20261206T134710Z` | `55abdd5` | **`PASS`**，三条 `evidence_requirement` 全部独立取证（workflow 最小权限 `contents: read`、无 `pull_request_target`/`secrets.*`、1548 个 tracked 文件零真实凭据）。但带 **2 条 MAJOR**：`S-01`（CI 裸 `pip install` 无版本、不在许可证白名单内）、`S-02`（`ci_plan_sync.py` 无必备命令锚点，`R-01` 的攻击**实测成立**）；另有 MINOR `S-03`..`S-05`、NIT `S-06`..`S-08` |
| 独立 QA Verifier（round 4） | `QA4-I1.1-001-qa4-20261206-135128` | `4873e41` | AC-01 `PASS`、AC-02 `PASS`、**全局 `FAIL`**（仅因 Head 在验证期间前进到 `9818a33`，按 DOC-44 旧轮证据失效）。7 条台账级 finding：`QA4-01`..`QA4-07`（+ `QA4-09`），无阻断性代码缺陷 |

两份原件在仓库外（`/tmp/maestro-verif/SEC-I1.1-001-20261206T134710Z/report.md`、
`/tmp/maestro-verif/QA4-I1.1-001-qa4-20261206-135128/report.md`），**未入库**。

### 4.2 本轮修复提交

| 提交 | 内容 |
|---|---|
| `c6360e3` | 台账收口：`result.json` 的 `status` 由虚高 `PASS` 收回 `FAIL`（`code_review` 最新裁定仍为 `CHANGES_REQUESTED`、`G-SEC` 未执行、两项 QA PASS 只对 `8d2d961` 有效）；`gate_results` 改为对当前 Head 的口径；删除"远端 Actions 未观测"，改为 `gh` 实测 run 表（`b6c506e` 是**红灯**，不是未观测）；`summary.md` 新增 §8；`I1.1-session.md` 的六类矩阵/两张修复循环表/客户端验证记录由空台账补齐 |
| `545e6c3` | `ci-run.json` 字段口径更正（该 artifact 只记 `passed` 布尔，**不记实际 exit code**）；补"干净树必须先跑 setup 再跑 17 步"的前提，否则必然 `16/17` |
| `4873e41` | 在 `545e6c3` 干净 worktree 重生成 `ci-run.json`（17/17，`worktree_clean=true`）；`result.json` 改为"以 `ci-run.json` 自身字段为权威"，消除自引用循环 |
| `9818a33` | G-SEC 修复：`S-01` 改 `pip install -r docs/tests/requirements.txt` 并精确 pin（SPDX 取自 wheel 内许可证**正文**）；`S-02` 新增 `REQUIRED_STEPS` 锚点 + 3 条负例自测；`S-04` 6 处 checkout 加 `persist-credentials: false`；`S-05` paths 补 `docs/tasks/**`、`docs/.maestro/**` 等；`S-06`/`S-07`/`S-08` NOTICE、`check_licenses`、`.gitignore` |
| `61f372c` | 在 `9818a33`（`ci_plan_sync.py` 已变，属 17 步输入）重生成 `ci-run.json`，`tested_commit` 记完整 40 位 SHA（首次误记 7 位短 SHA，已重做） |

### 4.3 逐项状态

| ID | 来源 | 状态 | 说明 |
|---|---|---|---|
| `S-01` | SEC（MAJOR） | FIXED | 两处裸 `pip install` → `-r docs/tests/requirements.txt`；`requirements.txt` 由范围改精确 pin。**残余风险如实登记：只 pin 版本、未 pin hash**，`check_licenses.py` 不扫 Python 包 |
| `S-02` | SEC（MAJOR） | FIXED | 新增 `REQUIRED_STEPS`（17 条 `(category, command, cwd)` 锚点）+ `missing_required_steps()`。反证：`/tmp/r01b` 双边删 `cargo test` → FAIL；`/tmp/r01d` 双边换 `true` → FAIL；**两次对称检查均无告警**，说明抓到的是新锚点 |
| `S-03` / `m-06` | SEC（MINOR） | **未做（如实登记）** | 12 处 `uses:` 仍为可变 ref。SEC 自身裁定"可合并，引入带 secret 的 workflow 时升级 BLOCKER"；固定 commit SHA 需联网解析上游 ref，盲改有把 CI 改红的实际风险，留待后续轮次或 D2 |
| `S-04` | SEC（MINOR） | FIXED | 6 处 `actions/checkout` 均 `persist-credentials: false`（YAML 解析后逐 job 断言通过） |
| `S-05` | SEC（MINOR） | FIXED | paths 由 13 条扩到 20 条，覆盖 `docs/tasks/**`、`docs/.maestro/**`、`docs/templates/**`、`docs/prototype/**`、`docs/references/**`、`docs/.gitignore`、`.gitignore`，并把 `docs/iterations/i1.1/**` 放宽为 `docs/iterations/**` |
| `S-06` | SEC（NIT） | FIXED | `NOTICE` 显式声明 `spikes/**` 不在清单范围；"无第三方 Rust crate"限定为 `src-tauri/` |
| `S-07` | SEC（NIT） | FIXED | `check_licenses.py` 合并 `dependencies` + `devDependencies` |
| `S-08` | SEC（NIT） | FIXED（部分） | `docs/.gitignore` 加 `.env`/`.env.*`（保留 `!.env.example`）；证据文件内本机路径的脱敏规范**未做**，属后续规范 |
| `QA4-01` | QA（Low） | FIXED | 已在 `9818a33` 刷新（`61f372c`）；并把"改 17 步输入必须同提交刷新 artifact"写入 §4.5 检查项 |
| `QA4-02` | QA（Low） | FIXED | `client_operation_validation.note` 中"顶层 `tested_commit_sha` 仍是 `e90908b`"已删（该句是 `55abdd5` 改字段时的漏改） |
| `QA4-03` | QA（Low） | FIXED | `I1.1-session.md` 不再写死"当前 Head = 某 SHA"，改为"以 `git log` 为准 + 写表时的快照" |
| `QA4-04` | QA（Low） | FIXED | 两门在 `result.json` 与矩阵中统一为 `NOT_TESTED`（对当前 Head 无裁定），历史 `PASS @8d2d961` 只作为注记 |
| `QA4-05` | QA（Low） | FIXED（**记录已按 QA5-04 更正**） | 实际做法是**删掉英文的 `Fix → Full Reverification Loop` 整张表、改为指向中文表的指针**，而不是"把两表格改成等价"——本行原文那样写属台账描述失真（`QA5-04`）。去重后"两表不等价"问题从根上消失，同时消除了一处双写漂移源（该双写已制造 `QA4-05` 与 `CR4-07` 两次 finding）。中文表 `:92` 单元格仍保留"`D-QA3-01` 已由 `e90908b` 重生成 artifact 处置"的表述，该表述**不准确**：`e90908b` 只刷新到 `e90908b`，`D-QA3-01` 直到 `545e6c3`/`9818a33`/`c420e08` 才被真正逐轮刷新，见 `QA4-01` |
| `QA4-06` | QA（**Medium**） | FIXED | §3.1 补登 QA3 行（此前 Round 3 只有 CR3，而两门 PASS 以 QA3 为依据）；并标注 CR3/QA3 原件未入库 |
| `QA4-07` | QA（Low） | FIXED | `summary.md` run 表补 `4873e41`、`9818a33` 等实测 run |
| `QA4-09` | QA（Low） | FIXED | `result.json` note 改为只给命令 + 判据，不再枚举当前 diff 文件名（`R4-01` 要求） |

### 4.4 本轮自测（实现者自测，**不构成 Gate 通过**）

| 命令 | 结果 |
|---|---|
| `python3 scripts/ci_plan_sync.py` | 0，`17 steps mirror ci.yml` |
| `python3 tests/test_ci_plan_sync_guard.py` | 0（7 → 12 条用例） |
| `python3 scripts/check_licenses.py` | 0 |
| 5 个文档守卫 + `test_schema_invariants` | 全 0 |
| `run_ci_plan.py --keep-going`（`9818a33` 干净 worktree，先 setup） | **17/17** |
| `shasum -a 256 -c SHA256SUMS.txt` | 320/320 `: OK` |
| 远端 Actions `4873e41` / `9818a33` | `success`（`47657374770` / `47657760809`），6/6 job |

### 4.5 本轮已知偏差与限制，以及新增检查项

1. **新增检查项（由 QA4-01 逼出）**：任何改动 17 个步骤**输入**的提交（`ci-plan.json`、`ci.yml` 的 `run:`、
   `scripts/*.py`、`tests/test_*.py`、`Cargo.lock`、`SHA256SUMS.txt`），**必须在同一轮里重生成
   `ci-run.json`**，否则 `tested_commit` 与 Head 脱节——这正是 `R3-01` 与 `QA4-01` 的同一模式，已两次复发。
2. **`S-03`/`m-06` 未做**：见 §4.3，不得据此声称"供应链已固定"。
3. **`R3-06`/`R3-08` 仍未做**：`ADAPTER_UNAVAILABLE` 无机器断言、plan schema 未进 CI。不得声称已解决。
4. **CR3 / QA3 / SEC / QA4 原件均未入库**：本文件只登记编号与结论。凡"依据 FIX-LOG 复核"实际无法复核逐条证据。
5. **G-SEC 的 `PASS` 针对 `55abdd5`**；其两条 MAJOR 的修复落在 `9818a33`，该修复本身**未经第二轮安全复审**。

## Round 5 — 2026-12-06

### 5.1 问题来源（第五轮独立角色产出）

| 来源 | Run ID | 对象 SHA | 结论 |
|---|---|---|---|
| 独立 Security Reviewer（G-SEC round 2） | `SEC5-I1.1-001-20261206T140240Z` | `d52cd83` | **`PASS`**。`S-01` 由 MAJOR **降 MINOR**（精确 pin 已消除裸包名安装，残余为"未 hash pin"，与可变 action ref 同级且更低）；`S-02` **闭合**——4 种攻击实测：双边删 `cargo test`、双边换 `true`、双边换 `sha256sum -c` 均 `EXIT=1`，清空 `REQUIRED_STEPS` 后自测套件整体红。新增 4 条 NIT（`SEC5-04`..`SEC5-07`） |
| 独立 QA Verifier（round 5） | `QA5-I1.1-001-20261206-140149` | `d52cd83` | AC-01 `PASS`、AC-02 `PASS`、**全局 `FAIL`**（因 `code_review` 对当前 Head 无 PASS 裁定、`security` 证据随后过期，非 AC 缺陷）。6 条探针全按期望方向；`QA4-01`..`QA4-06` 判闭合，`QA4-07` 部分闭合。新 finding `QA5-01`（**Medium**，台账自相矛盾）..`QA5-06` |
| 独立 Code Reviewer（round 5） | 见 §5.6 | — | 本轮结束时尚未返回，其结论与处置在下一轮记录，**不得据此声称已通过评审** |

原件在仓库外（`/tmp/maestro-verif/SEC5-…/report.md`、`/tmp/maestro-verif/QA5-…/report.md`），**未入库**。

### 5.2 本轮修复提交

| 提交 | 内容 |
|---|---|
| 本轮提交 | `missing_required_steps()` 就地规范化 command（`SEC5-05`）；非空性断言改为对锚点数量设下限 + 新增空白差异用例（`SEC5-04`/`SEC5-05`）；`run:` 为非字符串时给出可读 FAIL 而非 `AttributeError` traceback，并加回归用例（`QA5-05`）；`NOTICE` 更正 jsonschema 元数据措辞（`SEC5-06`）；根 `.gitignore` 补 `.env`（`SEC5-07`）；台账按双列口径消除重复叙述（`QA5-01`）、补 run 表（`QA5-02`）、更正 `status=FAIL` 残留（`QA5-03`）、更正 `QA4-05` 处置记录（`QA5-04`）、`status_reason` 分组措辞（`QA5-06`）；登记三条安全残余 |

### 5.3 逐项状态

| ID | 来源 | 严重度 | 状态 | 说明 |
|---|---|---|---|---|
| `SEC5-01` | SEC | MAJOR → **MINOR（降级）** | OPEN（残余，不修） | 版本 pin、未 hash pin。降级理由：pinned 版本 PyPI 文件级近似不可变，威胁模型上限 `contents: read` + 无 secrets。**措辞约束：不得表述为"供应链已审计"**；已写入 `result.json` limitations |
| `SEC5-02` | SEC | MINOR | OPEN（残余，不修） | 锚点不可抵御"自改 `REQUIRED_STEPS` + 重算 `SHA256SUMS.txt`"（`checksum` 步晚于 `ci plan sync` 执行）。纯对称绕过已闭合；剩余面仅 review 兜底 |
| `SEC5-03` | SEC | MINOR | OPEN（残余，不修） | 12 处 `uses:` 可变 ref。裁定：可合并；引入带 secret / 写权限 workflow 时升 BLOCKER |
| `SEC5-04` | SEC | NIT | FIXED | 自测非空性断言原为自指（清空锚点时退化成 `[]==[]` 恒过）；改为锚点数量下限，实测清空后抛 `AssertionError` |
| `SEC5-05` | SEC | NIT | FIXED | `missing_required_steps()` 就地规范化两侧 command；新增"空白差异不得误报"用例 |
| `SEC5-06` | SEC | NIT | FIXED | `NOTICE` 由"jsonschema declares no `License:` field"改为说明其有 `License-Expression:`、SPDX 取自 `COPYING` 正文 |
| `SEC5-07` | SEC | NIT | FIXED | 根 `.gitignore` 补 `.env`/`.env.*`，保留 `!.env.example`；实测 `.env` 被忽略、`.env.example` 不被忽略 |
| `QA5-01` | QA | **Medium** | FIXED | `summary.md` 抬头与 `I1.1-session.md` Review 段仍写"第四轮未复核""G-SEC 从未执行""3 轮"。**根因不是漏改，而是同一事实被复述了两次**：§8 表已改而抬头没改。处置改为"重复叙述一律删除，状态只留一个权威来源"（`summary.md` 抬头指向 §8 与 `result.json`；`session.md` Review 段指向矩阵表） |
| `QA5-02` | QA | Low | FIXED | run 表补 `d52cd83` 的 run `47658354754`，条数改 10 |
| `QA5-03` | QA | Low | FIXED | `limitations` 中"当前 `status=FAIL`"改为 `NOT_TESTED`（由 `FAIL` 改 `NOT_TESTED` 时漏改） |
| `QA5-04` | QA | Low | FIXED | `QA4-05` 处置记录失真已更正：实际是删英文表改指针，不是"两表改为等价" |
| `QA5-05` | QA | Low | FIXED | `run:` 为非字符串（YAML 裸 `true`/`yes`）时原抛 `AttributeError`；改为可读 `FAIL`，并加回归用例。方向原本即 fail-closed（exit 1），故非安全缺陷 |
| `QA5-06` | QA | Low | FIXED | `status_reason` 的"已过期"分组把 `real_client_operation` 与三门并列，易误读；已显式排除并说明其仍成立的判据 |

### 5.4 本轮自测（实现者自测，**不构成 Gate 通过**）

`ci_plan_sync` 0；守卫自测 0（12 条用例）；`check_licenses` 0；5 个文档守卫 0；`shasum -a 256 -c` 320/320 OK。
非字符串 `run` 负例实测输出：`ci_plan_sync: FAIL job j step 'rust test' has a non-string `run:` value True (bool)`。

### 5.5 本轮已知偏差与限制

1. **CR5 未返回**：见 §5.6 占位，本轮不得声称"已通过第四/五轮评审"。
2. **`SEC5-01`/`SEC5-02`/`SEC5-03` 三条残余未修**：分别是未 hash pin、锚点自改绕过、actions 可变 ref。三者均已进 `result.json` limitations，措辞约束一并写入。
3. **安全 PASS 绑定 `d52cd83`**：本轮提交改了 `ci_plan_sync.py`（17 步输入）与 `NOTICE`，故对最终 Head 该 PASS 过期，须重跑或按上述残余接受。
4. **`real_client_operation` 是唯一保持 `PASS` 的门**：依据是 `8e72f3d` 之后所有提交均不含 `src/` 与 `src-tauri/`。该判据可被任何触及构建输入的提交推翻。

### 5.6 CR5 与 Round 5 收口

CR5 派发因 429 频率限制未产出（无裁定，目录 `/tmp/maestro-verif/CR5-…` 为空），**不得计为任何裁定**。Round 5 的 SEC5/QA5 已在 §5.1 登记；其修复（`d65b979`）与 artifact 刷新（`30dca95`）已落。`code_review` 门在 Round 5 结束时仍 `NOT_TESTED`。

## Round 6 — 2026-12-06

### 6.1 问题来源（三个独立角色，均在 `30dca95` 上取证）

| 来源 | Run ID | 对象 SHA | 结论 |
|---|---|---|---|
| 独立 Code Reviewer（CR6，替代 CR5） | `CR6-I1.1-001-20261206T142311Z` | `30dca95` | **`CHANGES_REQUESTED`**：2 MAJOR / 4 MINOR / 1 NIT，0 BLOCKER。`R3-01`/`R4-01` 头号问题 CLOSED；SEC5-04..07、QA5-03..06 的代码修复逐条属实；剩余均为台账表述失真 |
| 独立 QA Verifier（QA6） | `QA6-I1.1-001-20261206-142316` | `30dca95` | AC-01 **PASS** / AC-02 **PASS**；两门建议升 `PASS@30dca95`；QA5-01..06 全闭合。3 条新 finding（QA6-01..03，均台账表述） |
| 独立 Security Reviewer（SEC6） | `SEC6-I1.1-001-20261206T142841Z` | `30dca95` | **PASS**，无 BLOCKER/MAJOR；三条 MINOR 维持、一条新 NIT（SEC6-04） |

三份原件在仓库外 `/tmp/maestro-verif/CR6-…/report.md`、`QA6-…/report.md`、`SEC6-…/report.md`，**未入库**。

### 6.2 本轮修复提交

| 提交 | 内容 |
|---|---|
| 本轮提交 | 根治台账复述式漂移：`result.json` 的 `status_reason` / `gate_last_verdicts` / `gate_results` / limitations，`summary.md` §4 run 表与 §8 六类矩阵，`I1.1-session.md` 轮次/阻塞项/六类矩阵/英文指针，全部改为**判据式单一权威**（不复述轮次、SHA、run 枚举、裁定编号）；回写 QA6/SEC6 的当前 Head 裁定；修 `FIX-LOG.md` 用例数与 QA4-09 描述；重算 `SHA256SUMS.txt`、重生成 `ci-run.json` |

### 6.3 逐项状态

| ID | 来源 | 严重度 | 状态 | 说明 |
|---|---|---|---|---|
| `CR6-01` | CR | **MAJOR** | FIXED | `result.json` `status_reason` 删除"从未经过第二轮安全复审"（被 SEC5/SEC6 PASS 证伪），改为不复述门裁定的判据式表述；`NOT_TESTED` 的正确理由由 `gate_last_verdicts` 承载 |
| `CR6-02` | CR | **MAJOR** | FIXED | 三处"最近一次独立裁定 @ `8d2d961`"改为指向 `gate_last_verdicts` / `FIX-LOG.md` 的指针，不再写死 SHA/轮次；`result.json` 的"最近一次 CR3""没有第四轮 CR 复核"同步删除 |
| `CR6-03` | CR | MINOR | FIXED | 三处"只改诊断可读性的提交"改为判据式"任何改动 17 步输入的提交都会使裁定失效" |
| `CR6-04` | CR | MINOR | FIXED | `summary.md` run 表由枚举式改为 `gh run list` 指针 + 判据；`result.json` limitations 同步；`QA5-02` 的 FIXED 记录以指针式持久化解 |
| `CR6-05` | CR | MINOR | FIXED | `I1.1-session.md` 轮次与 Round 5 状态改为指向 `FIX-LOG.md`；Round 6 行登记本轮三裁定 |
| `CR6-06` | CR | NIT | FIXED | 用例数 `10` → `12`（本文件两处） |
| `CR6-07` | CR | NIT | FIXED | QA4-09 处置描述更正为"只给命令 + 判据，不枚举文件名" |
| `QA6-01` | QA | MINOR | FIXED | 同 CR6-03（"一个提交" → 判据式） |
| `QA6-02` | QA | MINOR | FIXED | 同 CR6-04（run 表指针化） |
| `QA6-03` | QA | NIT | FIXED | 六类矩阵三文件回写 QA 两门 `PASS@30dca95` |
| `SEC6-01` | SEC | MINOR（维持） | OPEN（残余） | 未 hash pin；不得表述为"供应链已审计" |
| `SEC6-02` | SEC | MINOR（维持） | OPEN（残余） | 自改锚点 + 重算摘要可绕过自动化，仅 review 兜底 |
| `SEC6-03` | SEC | MINOR（维持） | OPEN（残余） | 12 处 `uses:` 可变 ref；引入带 secret/写权限 workflow 时升 BLOCKER |
| `SEC6-04` | SEC | NIT（新） | OPEN（残余） | 空白回归用例只覆盖 plan 侧，未覆盖 anchor 侧规范化（`test_ci_plan_sync_guard.py:175-183`）；SEC6 以 attackG 额外探针验证 anchor 侧 `missing=[]`，不阻断 |

### 6.4 本轮自测（实现者自测，**不构成 Gate 通过**）

改完台账后：`shasum -a 256 -c SHA256SUMS.txt` 须全 OK；`ci_plan_sync.py` 与文档守卫须 exit 0；
在最终 Head 干净 worktree 重生成 `ci-run.json`（17/17）。实测量见 `summary.md` §4 与本轮提交说明。

### 6.5 本轮已知偏差与限制

1. **`code_review` 仍 `NOT_TESTED`**：CR6 findings 修复后须由下一轮独立 CR 复核闭合，不得由实现者自授 PASS。
2. **四条安全残余（SEC6-01..04）维持**：均为 MINOR/NIT，SEC6 判可合并；引入带 secret 或写权限 workflow 时 `SEC6-03` 升 BLOCKER。
3. **远端 run 表已指针化**：不再枚举，以 `gh run list` 实测为准，避免第四次复发。
4. **判据式表述的边界**：`real_client_operation` 的 PASS 依赖"其后提交不含 `src/`/`src-tauri/`"；任何触及构建输入的提交都会使其失效并触发全量重验。

## Round 7 — 2026-12-06（最终复核与回写）

### 7.1 独立裁定来源

| 来源 | Run ID | 对象 SHA | 结论 |
|---|---|---|---|
| 独立 Code Reviewer（CR7，最终复核） | `CR7-I1.1-001-20261206T143915Z` | `8d03337` | **APPROVE**：`code_review` 建议升 `PASS`。CR6 两条 MAJOR 真闭合；CR6-03/06/07 闭合、CR6-04/05 PARTIAL；无新增 MAJOR/BLOCKER。QA6/SEC6 的 `applies_to_current_head=true` 经 diff 与副本复测成立；artifact 与远端 run 自洽 |

原件在仓库外 `/tmp/maestro-verif/CR7-I1.1-001-20261206T143915Z/report.md`，探针 `probes/00..15` 同目录，**未入库**。

### 7.2 本轮修复提交

| 提交 | 内容 |
|---|---|
| 回写提交 | 按 CR7 APPROVE 升 `code_review=PASS`、顶层 `status=PASS`；清理 CR7-01..04（result.json:6/:120、summary.md §4 更正段/§8 规则句、session.md Round 6 行/规则句/矩阵 code_review 格/英文段）；重算 `SHA256SUMS.txt`、重生成 `ci-run.json` |

### 7.3 逐项状态

| ID | 来源 | 严重度 | 状态 | 说明 |
|---|---|---|---|---|
| `CR7-01` | CR | MINOR | FIXED | `result.json` `tested_commit_sha_note` 删除"把两类门记为 NOT_TESTED"，改为指向 `gate_last_verdicts` / `gate_results` |
| `CR7-02` | CR | MINOR | FIXED | 删除"上表 10 条"与"见 summary.md §4 实测表"幽灵引用，统一为 `gh run list` 实测指针 |
| `CR7-03` | CR | MINOR | FIXED | session.md Round 6 行改记本轮裁定；英文段删除状态复述，仅保留指针 |
| `CR7-04` | CR | MINOR | FIXED | `result.json` / `summary.md` / `session.md` 的"SHA≠Head 一律 NOT_TESTED"规则补 `applies_to_current_head` 例外（经独立复核确认差异仅台账、被验证对象未变者记 PASS） |

### 7.4 终态

六类 Gate：`code_review`、`automated_unit_lint_typecheck`、`integration_contract_regression`、
`real_client_operation`、`security_performance_accessibility` 五门 `PASS`，`e2e_os_host` =
`NOT_APPLICABLE`（计划批准，非降级）；无 `FAIL` / `BLOCKED` / `NOT_TESTED`。顶层 `status=PASS`。
远端 run `47662067972`（`8d03337`）success、6/6 job 全绿。`DOC-045`：`tasks.yaml` 功能 PR 全程零改动；
完成状态在功能 PR 合并后单独在 main 写。安全残余 `SEC6-01..04`（未 hash pin / 自改锚点 / 可变 action ref /
空白用例未覆盖 anchor 侧）均为 MINOR/NIT，SEC6 判可合并；`SEC6-03` 在引入带 secret 或写权限 workflow 时升 BLOCKER。
