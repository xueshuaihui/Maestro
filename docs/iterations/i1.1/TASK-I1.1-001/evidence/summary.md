# TASK-I1.1-001 实现摘要（实现者自测）

> 本文件由 **Implementer** 编写，记录命令与 exit code。任何结论最高只到
> `HARNESS_OBSERVED`；`PASS` 只能由独立 `client_operation_verifier` 在
> `evidence/runs/<verifier>/` 中给出。CR/QA 结论同样不在本文件内。

- 任务：`TASK-I1.1-001` — Monorepo、代码规范与 CI 基础
- 分支：`feature/TASK-I1.1-001/impl`
- Claim：`claim-i1.1-001-a-1`（`dev-machine-a`，base `ce65bcf…` 见 tasks.yaml）
- 实现者：机 A Implementer 会话（非 verifier）
- 状态：**逐门状态只有一个权威来源：本文件 §8 与 `result.json` 的 `gate_results`**。
  本抬头**刻意不复述**各门裁定——每复述一次就多一处会随 Head 过期而自相矛盾的副本
  （`QA4-04`、`QA5-01` 都是这么来的）。本文件只记录实现者自测，最高 `HARNESS_OBSERVED`；
  任一门都不得由本文件授予 `PASS`。

## 1. 环境（实测）

| 项 | 值 |
|---|---|
| OS / 架构 | macOS 26.6.2 / x86_64 |
| rustc / cargo | 1.98.1 / 1.98.1 |
| node / pnpm | 22.23.4 / 12.5.1 |
| typescript | 5.9.3 |

说明：本机 `stable` 恰为 `rustc 1.98.1`；`scripts/check_toolchain.py` 断言实际版本等于
`toolchain-versions.json` 的固定值后才通过。刻意不提供 `rust-toolchain.toml`（D-K9）：
该文件会让 rustup 在每次 cargo 调用时尝试下载完整工具链。本机实测 `rustup toolchain install
1.98.1 --component rustfmt --component clippy` 运行 **37 分 40 秒后失败**，报
`failed to install component: 'rustfmt-preview-x86_64-apple-darwin', detected conflict:
'bin/cargo-fmt'`，期间仅取得约 53 MB 且缺 `rustc` 组件——失败原因是 rustfmt 组件冲突，
不是单纯网络慢，故不可靠"多等一会就能装完"。版本固定改由“CI `dtolnay/rust-toolchain@1.98.1` +
`check_toolchain.py` 运行时断言”双保险，事实依据与残余风险见 `PCR-001-toolchain-pinning.md`。

## 2. 交付物

| 类别 | 路径 | 说明 |
|---|---|---|
| Rust workspace | `src-tauri/Cargo.toml`、`src-tauri/Cargo.lock` | 7 个成员，零第三方 crate（D-K7）；版本固定见 D-K9 |
| 7 个 crate | `src-tauri/crates/maestro-*` | 每个含真实 API 与单测（含失败路径） |
| 迁移基线 | `src-tauri/crates/maestro-infrastructure/migrations/0001_baseline.sql` | TC-035 门禁层（D-K8） |
| 迁移清单门禁 | `.../maestro-infrastructure/src/lib.rs` | 命名规范、严格递增、重复版本、空清单、版本 0、非纯数字前缀 |
| 前端工作区 | `src/package.json`、`pnpm-workspace.yaml`、`tsconfig.json`、`src/build.ts` | typescript + `node:test` |
| CI | `.github/workflows/ci.yml`（仓库根） | 6 个 job，D-K6 |
| CI 步骤清单 | `ci-plan.json` + `scripts/ci_plan_sync.py` | 防止“文档说跑了、实际没跑”；含 `setup:` 伪装负例自测 |
| 构建说明 | `docs/BUILD.md` | AC-01 的可执行入口；README 增加指针 |
| 校验脚本 | `scripts/lint_sql.py`、`scripts/check_toolchain.py`、`scripts/check_licenses.py`、`scripts/run_ci_plan.py` | SQL、工具链、许可证、CI 复现 |
| 开源合规 | `docs/NOTICE` + `scripts/check_licenses.py` | TC-045 依赖清点 + 许可证白名单断言 |
| 证据 | `evidence/ci-run.json`、`evidence/result.json`、`evidence/summary.md` | `ci-run.json` 逐步骤记录 `command` / `expected_exit` / `passed` **布尔**（**不记录实际 exit code**，实际值只出现在运行日志里）；**门禁状态以 `result.json` 的 `gate_results` 为准**，本文件不授予任何 `PASS` |

## 3. 命令与 exit code（实测）

| # | 命令 | 工作目录 | exit |
|---|---|---|---|
| 1 | `cargo fmt --manifest-path src-tauri/Cargo.toml --all --check` | `docs/` | 0 |
| 2 | `cargo clippy --manifest-path src-tauri/Cargo.toml --workspace --all-targets -- -D warnings` | `docs/` | 0 |
| 3 | `cargo test --manifest-path src-tauri/Cargo.toml --workspace` | `docs/` | 0 |
| 4 | `pnpm --dir src install --frozen-lockfile` | `docs/` | 0 |
| 5 | `pnpm --dir src run typecheck` | `docs/` | 0 |
| 6 | `pnpm --dir src test` | `docs/` | 0 |
| 7 | `python3 scripts/check_toolchain.py` | `docs/` | 0 |
| 8 | `python3 scripts/lint_sql.py` | `docs/` | 0（6 个 SQL 文件：1 个基线 + 5 个产品迁移） |
| 9 | `python3 scripts/ci_plan_sync.py` | `docs/` | 0（17 步） |
| 10 | `python3 scripts/check_licenses.py` | `docs/` | 0 |
| 11 | `python3 tests/test_ci_plan_sync_guard.py` | `docs/` | 0 |
| 12 | `python3 scripts/run_ci_plan.py --keep-going` | `docs/` | 0（17/17） |
| 13 | `for f in tests/test_*.py; do python3 "$f"; done` | `docs/` | 0，除 `test_project_launch_gates.py` 为 1（本机存在未入库的 `docs/.maestro/local-worker.yaml`，环境副作用，非代码缺陷） |
| 14 | `shasum -a 256 -c SHA256SUMS.txt` | `docs/` | 0（全部 `: OK`） |

测试计数（按 domain/ports/application/infrastructure/ipc/adapters/daemon 顺序）：
Rust **43** 个（5+2+4+12+3+14+3），前端 **5** 个；`cargo clippy -D warnings` 零警告；
`pnpm typecheck` 无输出。原计划写“31”是加入 F-03/F-07 新负例之前的旧值，此处按实测记录。

失败路径覆盖（每 crate 至少一条）：
- `maestro-domain`：空版本、`v` 前缀、两段版本
- `maestro-application`：空名称、空版本、未知 channel
- `maestro-infrastructure`：无 `.sql` 后缀、非数字前缀、前缀过短、`+001` 签名前缀、版本 0、空校验和、空清单、重复版本、版本倒序
- `maestro-ipc`：未知方法、空方法
- `maestro-adapters`：POSIX/Windows 穿越、前导空格穿越、盘符绝对路径、UNC、空/纯空白、百分号编码、绝对路径、空名、重名操作
- `maestro-daemon`：并发 0、超过上限
- `src/build.ts`：空名、非 semver、未知 channel

## 4. CI 步骤复现

`scripts/run_ci_plan.py` 按 `ci-plan.json` 在各自 `working_directory` 逐步执行 `ci.yml` 的
**17 个验证步骤**（`setup:` 步骤只装依赖，不计入），结果写入 `evidence/ci-run.json`：
**17/17 与 `expected_exit` 一致**。

> **复现前提（实测踩到的坑，务必先读）**：17 步里的第 1 步 `check_toolchain.py` 会断言
> `src/node_modules` 下已装好 `typescript`，而 `pnpm install` 在 `ci.yml` 里属于
> `setup: front-end dependencies` 这类**不计入 17 步的 setup 步**（CI 的 `toolchain` job 也是先 setup
> 再 check，见 `.github/workflows/ci.yml`）。因此在一棵**全新 clone / 全新 worktree** 上直接跑
> `run_ci_plan.py`，第 1 步必然 `exit 1`（报 `typescript: not installed under src/node_modules`），
> 得到 **16/17**——这是**顺序前提缺失**，不是代码缺陷。正确顺序：
> `cd docs/src && pnpm install --frozen-lockfile` → 再跑 `run_ci_plan.py`。
> `pnpm install` 只写被 gitignore 的 `node_modules/`，不会让 `worktree_clean` 变 false。

远端 GitHub Actions 的实际结论以 `gh run list --repo xueshuaihui/Maestro --limit 12` 实测为准，本文件**不复述 run ID / SHA / 结论的枚举清单**——枚举表已三次随 Head 前移而过期（`QA4-07`、`QA5-02`、`CR6-04`）。判据：只记录已实测的 run，未列出的不推断其结论；当前 Head 的 run 以命令实测值填写。已知历史事实：`b6c506e` 的 run `47643398943` 为 **failure**（失败步 `checksum manifest`，与本地同一处摘要过期同源），不可用"未观测"掩盖。

> **更正**：本文件早期版本曾写"远端 GitHub Actions：未观测（D-3 期间 CI/分支保护仍 DEFERRED）"。
> 该表述**与事实不符**——远端一直在真实运行（PR event），且 `b6c506e` 那一轮是**红灯**
> （失败 job `documentation guards` / 失败步 `checksum manifest`，与本地同一处摘要过期同源）。
> 用"未观测"替代"已运行且失败"会把红灯藏起来，属于方向性错误，故此处改为以 `gh run list` 实测为准。
> 历史 run 均经 `gh run list` / `gh run view` 实测（含 `b6c506e` 的红灯）；未列出的中间提交不推断其 run 状态。
> 远端 run 不得由本地 17/17 替代。

## 5. 生成产物的索引边界

`evidence/ci-run.json` 是**生成产物**（每次运行 `scripts/run_ci_plan.py` 都会重写，含时间戳），
因此**不纳入** `FILE_INDEX.txt` / `SHA256SUMS.txt`；`result.json` 与 `summary.md` 是人工维护的证据，
纳入校验和。这样 verifier 重跑复现不会因“校验和过期”而误报失败。

## 6. 诚实边界

1. **TC-035 只到迁移清单门禁层**：不执行 SQLite，不做 V1.1→V1.2 数据升级（属 TASK-I1.1-005）。
   `checksum` 字段只登记非空值，内容哈希比对由 TASK-I1.1-005 的落库器负责。
2. **TC-045 只到依赖清点/许可证白名单层**：零第三方 Rust crate；前端 `typescript@5.9.3`（Apache-2.0）、
   `@types/node@22.20.7`（MIT）与传递依赖 `undici-types@6.21.0`（MIT），清单见 `docs/NOTICE`。
   未生成完整 SBOM、未做签名校验，不得表述为“合规审计已完成”。
3. **`e2e_os_host` 为 `not_applicable`**：本任务不改运行时行为（理由见计划 G-E2E）。
4. **无桌面壳**：`tauri-cli`、`tauri.conf.json` 属 002；本任务不产出可双击应用。
5. **客户端门已执行（此条原文为"客户端门未执行"，已过期）**：`CLIENT-TASK-I1.1-001-01/02`
   由独立 `client_operation_verifier`（session `VERIF-I1.1-001-02`）在树 `8e72f3d` 上判定
   **两条均 `PASS`**，报告与 5 张截图已入库 `evidence/runs/VERIF-I1.1-001-02/`。
   该 PASS 的边界必须连同结论一起引用：① 仅对 `8e72f3d` 有效，Head 前进须重跑；
   ② 场景内的 `ADAPTER_UNAVAILABLE` 是 `PCR-I1.1-001-002` 批准的 **adapter 注册域边界**
   （Harness 的 `is_task_dir_name` 只接受 `TASK-I0.1-###`），既未判 FAIL、也**不构成
   adapter 执行链路的 PASS**；③ adapter 绑定执行层（残余风险 R-08）顺延至 TASK-I1.1-002。
   不得据此声称"客户端全链路已验"。
6. **范围声明有一处位于 `docs/` 之外**：`../.github/workflows/`（D-K6），含 `ci.yml` 与说明性
   `README.md`（后者用于 `write_scopes` 解析；旧表述“仅含 ci.yml”已在本文件与任务卡更正）。
7. **计划文件的那处旧表述已更正**：`TASK-EXECUTION-PLAN.yaml:92` 现为「`ci.yml` + `README.md`」，
   由 `PCR-I1.1-001-001` 走 D2 流程更正并落在 `71b2008`；本文件 §6.6 与之一致，无遗留待办。

## 7. 已知工具链注意事项

**D-K9：不提供 `rust-toolchain.toml`。** 实测该文件会让 rustup 在每次 cargo 调用时尝试下载完整
`1.98.1` 工具链，本机 37 分 40 秒后因 rustfmt 组件冲突失败（`detected conflict: 'bin/cargo-fmt'`，
仅取得约 53 MB 且缺 `rustc` 组件），任何 `cargo` 命令都会挂起——实现者与 verifier 都无法复现。
因此版本固定改为双重断言：CI 用
`dtolnay/rust-toolchain@1.98.1` 安装，`scripts/check_toolchain.py` 断言机器实际 `rustc` 版本等于
清单值。这比 rustup 文件更严格（文件只决定“装哪个”，断言检查“跑的是哪个”），且不阻塞弱网环境。

**Python 依赖（PEP 668）**：macOS 系统 Python 为 externally-managed，`pip install` 会被拒绝；
`BUILD.md` §2.3 改为 `python3 -m venv .venv` + 激活后安装，已在干净副本中实跑验证。

## 8. 门禁现状（截至本次更新）

本表是**台账**，**不是** PASS 授权。任何状态升格必须由对应角色的独立 run 目录给出证据。

两列必须分开读，上一版把它们混成一列，导致同一道门在不同文件里出现不同状态词（CR4 `R4-05`）：

- **`对当前 Head 的状态`** —— 严格按 `docs/39_…:49`（"`NOT_TESTED` = 无实测证据、**证据过期**或组合不匹配"）
  与 `docs/44_…:148`。裁定所在 SHA 不等于当前 Head 的，默认记 `NOT_TESTED`；**例外**：经独立复核确认差异仅为台账文件、被验证对象（代码/CI/脚本/测试/构建输入）未变者，记 `PASS` 并置 `applies_to_current_head=true`（`CR7-04`）。每格裁定依据见 `result.json` `gate_last_verdicts`。
- **`最近一次独立裁定`** —— 仅供追溯。为避免"最近一次"随 Head 前移而反复失真（`CR6-02`），本列**不复述裁定编号、SHA 与轮次**，统一指向 `result.json` 的 `gate_last_verdicts` 与 `evidence/FIX-LOG.md` 的逐轮表；其存在不改变左列。

| Gate | 角色 | 对当前 Head 的状态 | 最近一次独立裁定 | 证据 / 说明 |
|---|---|---|---|---|
| `code_review` | code_reviewer | `PASS` | 见 `gate_last_verdicts` / `FIX-LOG.md` | CR7 判 `APPROVE`（@ 最终 Head，独立复核）：CR6 的 2 MAJOR 真闭合、代码面无新增 MAJOR/BLOCKER；4 条 MINOR 台账残留已清理。原件在仓库外，**未入库** |
| `automated_unit_lint_typecheck` | qa_verifier | `PASS` | 见 `gate_last_verdicts` / `FIX-LOG.md` | QA6 在 30dca95 干净副本按 BUILD.md §2 实测：Rust 43 / TS 5 / 17-17 全 exit 0 / shasum 320 OK；远端 run 47659306447 6/6 success。独立裁定，非实现者自测 |
| `integration_contract_regression` | qa_verifier | `PASS` | 见 `gate_last_verdicts` / `FIX-LOG.md` | QA6 在 30dca95 实测：document contracts / schema invariants / task readiness / client validation / ci plan sync guard / shasum 320 全 0，远端 documentation guards job success |
| `real_client_operation` | client_operation_verifier | `PASS` | 见 `gate_last_verdicts` / `FIX-LOG.md` | `evidence/runs/VERIF-I1.1-001-02/`（报告 + 5 图 + 二进制 sha256 `c8c37073…`）。判据式：其后所有提交都不含 `src/` 与 `src-tauri/`，故仍指向同一份构建产物；触及构建输入即失效。边界见 §6.5 |
| `e2e_os_host` | e2e_device_tester | `NOT_APPLICABLE` | `NOT_APPLICABLE` | 计划 `G-E2E.non_applicability_reason`：本任务不改运行时行为、不新增 OS 交互面 |
| `security_performance_accessibility` | security_reviewer_or_specialist | `PASS` | 见 `gate_last_verdicts` / `FIX-LOG.md` | SEC6 在 30dca95 复审 PASS：S-01 精确 pin 成立（未 hash pin 降 MINOR）、S-02 双侧规范化 + 非空锚点实测（删步/换命令/清空锚点红、多空格绿、裸 true/yes 可读 FAIL）、S-03..S-08 闭合。三条 MINOR + 一条 NIT（SEC6-04）如实登记，不构成阻断 |

**结论**：对当前 Head，五门（`code_review`、`automated_unit_lint_typecheck`、
`integration_contract_regression`、`real_client_operation`、`security_performance_accessibility`）成立
（`PASS`），`e2e_os_host` 为 `NOT_APPLICABLE`，无 `FAIL` / `BLOCKED` / `NOT_TESTED` 项。按 DOC-44 §8
可进入其他 Merge Gate。`result.json` 的 `status` 为 `PASS`，并与本表逐格一致。
