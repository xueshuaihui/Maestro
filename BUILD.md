# Maestro 构建与验证说明（BUILD）

本文件是 TASK-I1.1-001 的交付物，对应验收标准 AC-01「干净 clone 可按 README 构建」。
它描述的是**当前骨架**（I1.1 起点），不是 V1.0 的完整构建说明——业务功能、桌面壳与
SQLite 由后续任务按卡片逐步引入。

## 0. 路径约定（先读这一段）

**仓库根即项目根**：cargo/pnpm 的清单、契约、迁移、CI 脚本与守卫都在这里。

```
<repo>/                      <- 项目根 = git 根；CI 在 .github/workflows/
├── src-tauri/               <- Rust workspace 根（Cargo.toml）
├── src/                     <- 前端 TS 工作区（package.json）
├── contracts/  migrations/  <- IPC/事件契约、SQL 迁移
├── scripts/                 <- CI 校验脚本（python3）
├── tests/                   <- 文档/契约/结构守卫（python3）
├── .maestro/                <- 项目控制面（bootstrap / assignment / schema）
└── docs/                    <- 规格、任务卡、迭代记录与真机证据
```

下文命令的 **cwd 随工具链而变**，与 CI 的 `working-directory` 一一对应：
python 守卫与文本资产清单在仓库根执行；cargo 命令在 `src-tauri/`；pnpm 命令用
`--dir src`。不再有 `--manifest-path` 前缀，但 cargo 需要进 `src-tauri/`（它是 workspace 根，
仓库根没有 `Cargo.toml`）——这与 CI 的 `working-directory: src-tauri` 是同一件事。

## 1. 先决条件

| 工具 | 版本 | 用途 | 固定方式 |
|---|---|---|---|
| rustc / cargo | 1.98.1 | Rust workspace | CI `dtolnay/rust-toolchain@1.98.1` + `scripts/check_toolchain.py` 断言 + `Cargo.toml` `rust-version = "1.98"`（D-K9） |
| rustfmt / clippy | 随工具链组件 | fmt / lint | CI 的 `components: rustfmt, clippy` |
| node | 22.23.4（>=22） | 前端构建与单测 | `src/package.json` `engines.node` |
| pnpm | 12.5.1 | 前端包管理与 lockfile | `src/pnpm-lock.yaml` |
| python3 | 3.x + `pyyaml` `jsonschema` | 文档/契约/SQL 校验 | `tests/requirements.txt`（用 venv 安装，见 §2.3） |
| tauri-cli | **尚未需要** | 仅在 002 引入桌面壳后使用 | 见 §7 已知限制 |

版本真值与机器实测的对照记录在 `docs/iterations/i1.1/TASK-I1.1-001/toolchain-versions.json`，
并由 `scripts/check_toolchain.py` 在 CI 中断言——两者不一致即构建失败，不允许“文档写 A、机器跑 B”。

## 2. 干净 clone 后的完整构建

```bash
git clone <repo-url> maestro && cd maestro

# 2.1 Rust workspace（7 个 crate，零第三方依赖）；cwd = src-tauri/
cd src-tauri
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cd ..

# 2.2 前端工作区（typescript + node:test）
pnpm --dir src install --frozen-lockfile
pnpm --dir src run typecheck
pnpm --dir src test

# 2.3 Python 依赖（pyyaml/jsonschema），用 venv 安装
#     macOS 自带 Python 受 PEP 668 externally-managed 限制，直接 pip install 会被拒绝；
#     venv 是唯一在干净机器上稳定可用的方式，安装后所有 python3 命令都走 venv。
python3 -m venv .venv
. .venv/bin/activate
python3 -m pip install -r tests/requirements.txt

# 2.4 仓库、契约与许可证校验（cwd = 仓库根）
python3 scripts/check_toolchain.py
python3 scripts/lint_sql.py
python3 scripts/ci_plan_sync.py
python3 scripts/check_licenses.py
python3 tests/test_document_contracts.py
python3 tests/test_schema_invariants.py
python3 tests/test_doc_encoding.py
python3 tests/test_task_readiness.py
python3 tests/test_client_validation_contracts.py
python3 tests/test_ci_plan_sync_guard.py

# 2.5 文本资产校验和（本机 macOS 没有 sha256sum，用 shasum；CI 在 Linux 用 sha256sum）
(cd docs && shasum -a 256 -c SHA256SUMS.txt)
```

预期结果：上述命令全部 exit 0；`cargo test` 输出 43 个测试通过（7 个 crate 合计），
`pnpm test` 输出 5 个测试通过，`pnpm run typecheck` 无输出，
`shasum -a 256 -c docs/SHA256SUMS.txt`（在 `docs/` 下执行）每行以 `: OK` 结尾。

> 为何没有 `rust-toolchain.toml`（D-K9）：该文件会让 rustup 在**每次** cargo 调用时尝试下载
> 指定的完整工具链；在弱网/离线环境里表现为“cargo 长时间无输出”，使实现与验证都无法进行。
> 因此版本固定改由两处保证——CI 用 `dtolnay/rust-toolchain@1.98.1`，本地由
> `scripts/check_toolchain.py` 断言 `rustc == 1.98.1`（不符即失败）。这两道断言比 rustup
> 文件更严格：rustup 文件只影响“装哪个”，断言检查“实际在跑哪个”。

## 3. 目录结构与各 crate 职责

| 路径 | 职责 | 本任务交付 |
|---|---|---|
| `src-tauri/crates/maestro-domain` | 领域值对象（`SemVer` 及其错误） | 骨架 + 单测 |
| `src-tauri/crates/maestro-ports` | 端口 trait（`Clock` / `IdGenerator`） | 骨架 + 单测 |
| `src-tauri/crates/maestro-application` | 用例级规则（`BuildInfo` 与 `Channel`） | 骨架 + 单测 |
| `src-tauri/crates/maestro-infrastructure` | 迁移清单门禁 + 基线迁移 SQL | 骨架 + 单测（TC-035 层） |
| `src-tauri/crates/maestro-ipc` | IPC 方法 allow-list（fail-closed） | 骨架 + 单测 |
| `src-tauri/crates/maestro-adapters` | 描述符校验（拒绝路径穿越） | 骨架 + 单测 |
| `src-tauri/crates/maestro-daemon` | 并发上限配置与校验 | 骨架 + 单测 |
| `src/` | 前端工作区（`build.ts` 及其单测） | 骨架 + 单测 |

## 4. CI 做什么

`.github/workflows/ci.yml` 有 6 个 job：`toolchain`、`rust`、`node`、`sql`、`yaml_json`、`doc_guards`。
每个 `run:` 步骤与 `docs/iterations/i1.1/TASK-I1.1-001/ci-plan.json` 一一对应（当前 17 个验证步骤），
`scripts/ci_plan_sync.py` 在 CI 中强制两者一致；任何 `continue-on-error` 或 `if: false`
（含 `if: ${{ false }}` 形态）都会让该脚本失败，且只有两条**精确名字**的 `setup:`
步骤允许跳过（`setup: front-end dependencies`、`setup: python deps`）——把检查改名为
`setup: …` 逃不过镜像检查，静默跳过比红色构建更危险。

`ci-plan.json` 是**步骤清单**，不是“远端 CI 已跑过”的证据。D-3 期间 CI 与分支保护仍为 DEFERRED，
真实客户端验证时若 GitHub Actions 未实际运行，必须记 `NOT_RUN` 并说明原因，不得用本地复现冒充绿。

## 5. 证据与验证边界（本任务诚实说明）

| 项 | 层级 | 说明 |
|---|---|---|
| AC-01 构建 | 已由实现者本地实测（`HARNESS_OBSERVED`） | 命令与 exit code 见 `docs/iterations/i1.1/TASK-I1.1-001/evidence/summary.md` |
| AC-02 CI 检查 | 工作流文件 + 本地逐步复现 | 远端 Actions 是否运行须由 verifier 独立记录 |
| TC-035 | **仅迁移清单门禁层**（D-K8） | 不做 SQLite 执行，不做 V1.1→V1.2 数据升级；属 TASK-I1.1-005 |
| TC-045 | **仅依赖清点与许可证白名单层**（D-K8） | 零第三方 Rust crate；前端 `typescript@5.9.3`（Apache-2.0）、`@types/node@22.20.7`（MIT）及其传递依赖 `undici-types@6.21.0`（MIT）；清单见 `NOTICE`，`scripts/check_licenses.py` 断言白名单。未生成完整 SBOM、未做签名校验 |
| 真实客户端门 | `NOT_TESTED` | 必须由独立 `client_operation_verifier` 执行 CLIENT-TASK-I1.1-001-01/02 |

## 6. 常见失败与处理

| 现象 | 原因 | 处理 |
|---|---|---|
| `cargo clippy` 报 `-D warnings` 失败 | 新增代码带 lint 警告 | 修代码，不要关闭 lint |
| `pnpm install --frozen-lockfile` 失败 | lockfile 与 package.json 不一致 | 重新 `pnpm install` 并提交 lockfile，不要去掉 `--frozen-lockfile` |
| `ci_plan_sync` 报 step 不一致 | 改了 workflow 没同步 ci-plan.json | 同步两处；这是有意设计的强耦合 |
| `check_toolchain` 报版本不符 | 机器工具链与 manifest 不一致 | 装成 manifest 的版本，或经评审后更新 manifest |
| `sha256sum -c` / `shasum -a 256 -c` 失败 | 改了文本资产没重算索引 | 重新生成 `FILE_INDEX.txt` / `SHA256SUMS.txt` |
| `check_licenses` 报白名单外许可 | 新增依赖未登记或版本变了 | 更新 `NOTICE` 与白名单断言，二者同一提交 |
| `test_task_readiness` 报 scope 不存在 | 声明的写入范围还没落地 | 见 D-K6：CI 目录先以说明文件占位 |

## 7. 已知限制（不是缺陷，是范围）

- **没有桌面壳**：`tauri-cli` 与 `src-tauri/tauri.conf.json` 属 TASK-I1.1-002，本任务不引入，
  因此不会产出可双击运行的桌面应用。
- **零第三方 Rust crate**（D-K7）：这是为了让 CI 基线在离线环境也能跑通；serde/sqlx/tauri
  等真实依赖由 002 起按各自卡片引入并锁定。
- **前端没有页面**：只有可测的 `build.ts` 值对象；UI 框架与页面属 002 及后续。
- **仓库根即项目根**（repo-root migration）：2026-12-06 之前 `docs/` 被当作项目根，
  cargo/pnpm/tauri-cli/rust-analyzer 全部需要路径覆盖，CI 范围声明也要写 15 行。
  迁移后代码、契约、工具位于仓库根，`docs/` 只保留规格、任务、迭代记录与真机证据；
  历史证据（`docs/spikes/**`、`docs/iterations/**/evidence/**`）**不迁移、不改写**，
  其中的路径是当时实际执行的记录。
