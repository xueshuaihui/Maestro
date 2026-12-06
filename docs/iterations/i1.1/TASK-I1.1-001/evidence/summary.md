# TASK-I1.1-001 实现摘要（实现者自测）

> 本文件由 **Implementer** 编写，记录命令与 exit code。任何结论最高只到
> `HARNESS_OBSERVED`；`PASS` 只能由独立 `client_operation_verifier` 在
> `evidence/runs/<verifier>/` 中给出。CR/QA 结论同样不在本文件内。

- 任务：`TASK-I1.1-001` — Monorepo、代码规范与 CI 基础
- 分支：`feature/TASK-I1.1-001/impl`
- Claim：`claim-i1.1-001-a-1`（`dev-machine-a`，base `ce65bcf…` 见 tasks.yaml）
- 实现者：机 A Implementer 会话（非 verifier）
- 状态：`NOT_TESTED`（客户端门未执行）

## 1. 环境（实测）

| 项 | 值 |
|---|---|
| OS / 架构 | macOS 26.6.2 / x86_64 |
| rustc / cargo | 1.98.1 / 1.98.1 |
| node / pnpm | 22.23.4 / 12.5.1 |
| typescript | 5.9.3 |

说明：本机 `stable` 恰为 `rustc 1.98.1`；`scripts/check_toolchain.py` 断言实际版本等于
`toolchain-versions.json` 的固定值后才通过。刻意不提供 `rust-toolchain.toml`（D-K9）：
该文件会让 rustup 在每次 cargo 调用时尝试下载完整工具链，本机实测 20 分钟未完成（缺 `rustc`
组件），使实现与验证都不可执行；版本固定改由“CI `dtolnay/rust-toolchain@1.98.1` +
`check_toolchain.py` 运行时断言”双保险。

## 2. 交付物

| 类别 | 路径 | 说明 |
|---|---|---|
| Rust workspace | `src-tauri/Cargo.toml`、`src-tauri/Cargo.lock` | 7 个成员，零第三方 crate（D-K7）；版本固定见 D-K9 |
| 7 个 crate | `src-tauri/crates/maestro-*` | 每个含真实 API 与单测（含失败路径） |
| 迁移基线 | `src-tauri/crates/maestro-infrastructure/migrations/0001_baseline.sql` | TC-035 门禁层（D-K8） |
| 迁移清单门禁 | `.../maestro-infrastructure/src/lib.rs` | 命名规范、严格递增、重复版本、空校验和 |
| 前端工作区 | `src/package.json`、`pnpm-workspace.yaml`、`tsconfig.json`、`src/build.ts` | typescript + `node:test` |
| CI | `.github/workflows/ci.yml`（仓库根） | 6 个 job，D-K6 |
| CI 步骤清单 | `ci-plan.json` + `scripts/ci_plan_sync.py` | 防止“文档说跑了、实际没跑” |
| 构建说明 | `docs/BUILD.md` | AC-01 的可执行入口；README 增加指针 |
| 校验脚本 | `scripts/lint_sql.py`、`scripts/check_toolchain.py`、`scripts/run_ci_plan.py` | SQL、工具链、CI 复现 |
| 证据 | `evidence/ci-run.json`、`evidence/result.json` | 逐步 exit code；状态 `NOT_TESTED` |

## 3. 命令与 exit code（实测）

| # | 命令 | 工作目录 | exit |
|---|---|---|---|
| 1 | `cargo fmt --manifest-path src-tauri/Cargo.toml --check` | `docs/` | 0 |
| 2 | `cargo clippy --manifest-path src-tauri/Cargo.toml --workspace --all-targets -- -D warnings` | `docs/` | 0 |
| 3 | `cargo test --manifest-path src-tauri/Cargo.toml --workspace` | `docs/` | 0 |
| 4 | `pnpm --dir src install --frozen-lockfile` | `docs/` | 0 |
| 5 | `pnpm --dir src run typecheck` | `docs/` | 0 |
| 6 | `pnpm --dir src test` | `docs/` | 0 |
| 7 | `python3 scripts/check_toolchain.py` | `docs/` | 0 |
| 8 | `python3 scripts/lint_sql.py` | `docs/` | 0 |
| 9 | `python3 scripts/ci_plan_sync.py` | `docs/` | 0 |
| 10 | `python3 scripts/run_ci_plan.py`（CI 15 步逐步复现） | `docs/` | 0（15/15） |

测试计数：Rust **31** 个（5+4+3+5+9+3+2），前端 **5** 个；`cargo clippy -D warnings` 零警告；
`pnpm typecheck` 无输出。

失败路径覆盖（每 crate 至少一条）：
- `maestro-domain`：空版本、`v` 前缀、两段版本
- `maestro-application`：空名称、空版本、未知 channel
- `maestro-infrastructure`：无 `.sql` 后缀、非数字前缀、前缀过短、空校验和、重复版本、版本倒序
- `maestro-ipc`：未知方法、空方法
- `maestro-adapters`：`../` 穿越、绝对路径、空名、重名操作
- `maestro-daemon`：并发 0、超过上限
- `src/build.ts`：空名、非 semver、未知 channel

## 4. CI 步骤复现

`scripts/run_ci_plan.py` 按 `ci-plan.json` 在各自 `working_directory` 逐步执行 `ci.yml` 的
**15 个验证步骤**（`setup:` 步骤只装依赖，不计入），结果写入 `evidence/ci-run.json`：
**15/15 与 `expected_exit` 一致**。

远端 GitHub Actions：**未观测**（D-3 期间 CI/分支保护仍 DEFERRED）。该值不得由本地复现替代，
必须由 verifier 在 PR 页面独立确认并记录 `NOT_RUN` 或 run URL。

## 5. 生成产物的索引边界

`evidence/ci-run.json` 是**生成产物**（每次运行 `scripts/run_ci_plan.py` 都会重写，含时间戳），
因此**不纳入** `FILE_INDEX.txt` / `SHA256SUMS.txt`；`result.json` 与 `summary.md` 是人工维护的证据，
纳入校验和。这样verifier 重跑复现不会因“校验和过期”而误报失败。

## 6. 诚实边界

1. **TC-035 只到迁移清单门禁层**：不执行 SQLite，不做 V1.1→V1.2 数据升级（属 TASK-I1.1-005）。
2. **TC-045 只到依赖清点/许可证层**：零第三方 Rust crate；前端仅 typescript + @types/node（Apache-2.0）。未生成完整 SBOM、未做签名校验，不得表述为“合规审计已完成”。
3. **`e2e_os_host` 为 `not_applicable`**：本任务不改运行时行为（理由见计划 G-E2E）。
4. **无桌面壳**：`tauri-cli`、`tauri.conf.json` 属 002；本任务不产出可双击应用。
5. **客户端门未执行**：`CLIENT-TASK-I1.1-001-01/02` 均 `NOT_TESTED`。
6. **范围声明有一处位于 `docs/` 之外**：`../.github/workflows/`（D-K6），仅含 `ci.yml`。

## 7. 已知工具链注意事项

**D-K9：不提供 `rust-toolchain.toml`。** 实测该文件会让 rustup 在每次 cargo 调用时尝试下载完整
`1.98.1` 工具链，本机 20 分钟仍未取得 `rustc` 组件（53MB 停在半装状态），任何 `cargo` 命令都会
挂起——实现者与 verifier 都无法复现。因此版本固定改为双重断言：CI 用
`dtolnay/rust-toolchain@1.98.1` 安装，`scripts/check_toolchain.py` 断言机器实际 `rustc` 版本等于
清单值。这比 rustup 文件更严格（文件只决定“装哪个”，断言检查“跑的是哪个”），且不阻塞弱网环境。
