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

1. 在 `7436c58`（或其后续文档提交）上重跑 **独立 CR** 与 **独立 QA**。
2. 在**同一 SHA** 上执行 `G-CLIENT` 两条 `client_regression_smoke` 场景（`CLIENT-TASK-I1.1-001-01/02`）。
3. 执行 `G-SEC`。
4. 全部通过后，才由主分支状态 PR 写 `completion` 并把 `tasks.yaml` 的 `status` 由 `claimed` 改为 `completed`。
