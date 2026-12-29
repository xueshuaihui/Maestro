# Maestro 构建与验证说明（BUILD）

> **2026-12-28 新基线重写（2026-12-29 执行态更新）**：本文描述当前仓库的构建与验证入口。旧版（I1.1-001 骨架时代，"没有桌面壳/零第三方依赖"）已过时，原文取回 `git show baseline-reset-pre:BUILD.md`。2026-12-28 暂停已解除，第一阶段 I0–I8 执行中；产品文档统一在飞书知识库（<https://my.feishu.cn/wiki/H7CPwyUTLiVER2k7fgQcZwTinfe>），现状三态见线上 `00 现状盘点`，现行项目指令与规则见 `.rules/README.md` 与 `.rules/engineering.md`。

## 0. 路径约定

**仓库根即项目根**。cargo 命令在 `src-tauri/`（workspace 根）；pnpm 命令用 `--dir src`；python 守卫在仓库根。与 CI 的 `working-directory` 一一对应。

```
<repo>/
├── src-tauri/        Rust workspace（7 crate + desktop 壳 crate）
├── src/              前端（React 19 + TS + antd 6 + Vite）
├── contracts/        IPC 契约四件套
├── migrations/       SQLite 迁移链 0001–0008
├── data/             内置工作流资产
├── prototype/web/    交互事实基准（新原型，仅参照）
├── scripts/          活工具链（构建环境/契约同步/真机驱动等）
├── tests/            守卫与测试资产
├── deploy/           安装与发布脚本（per-user，无 UAC）
├── ops/ledger/       CI 镜像计划、工具链版本清单、依赖锁摘要
└── .rules/           项目级规则（线上文档维护、飞书 CLI、工程纪律、原型边界）
```

## 1. 先决条件

| 工具 | 版本 | 固定方式 |
|---|---|---|
| rustc / cargo | 1.98.1 | CI `dtolnay/rust-toolchain@1.98.1` + `scripts/check_toolchain.py` 断言（清单：`ops/ledger/toolchain-versions.json`） |
| rustfmt / clippy | 随工具链组件 | CI `components: rustfmt, clippy` |
| node | 22.23.4 | `src/package.json` engines + CI `actions/setup-node` |
| pnpm | 12.5.1 | CI `pnpm/action-setup` + lockfile |
| python3 | 3.x + pyyaml/jsonschema | `tests/requirements.txt`（venv 安装） |
| tauri-cli | 2.x | 桌面打包（`src-tauri/desktop/tauri.conf.json`） |

刻意不提供 `rust-toolchain.toml`（D-K9）：避免 rustup 每次 cargo 调用尝试整包下载；版本固定由"CI 固定版本 + check_toolchain 运行时断言"双保险。

## 2. 干净 clone 后的构建与验证

```bash
git clone <repo-url> maestro && cd maestro

# 2.1 Rust workspace（cwd = src-tauri/）
cd src-tauri
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cd ..

# 2.2 前端
pnpm --dir src install --frozen-lockfile
pnpm --dir src run typecheck
pnpm --dir src test

# 2.3 Python 依赖（macOS PEP 668：必须 venv）
python3 -m venv .venv
. .venv/bin/activate
python3 -m pip install -r tests/requirements.txt

# 2.4 仓库、契约与守卫（cwd = 仓库根）
python3 scripts/check_toolchain.py
python3 scripts/lint_sql.py
python3 scripts/ci_plan_sync.py
python3 scripts/check_licenses.py
python3 tests/test_document_contracts.py
python3 tests/test_schema_invariants.py
python3 tests/test_doc_encoding.py
python3 tests/test_launch_gates.py
python3 tests/test_installer_smoke.py
python3 tests/test_ci_plan_sync_guard.py
python3 scripts/rules_lifecycle.py --verify
```

预期：上述命令全部 exit 0。测试数量以实测为准（不在此钉死数字，防止文档漂移）；`check_toolchain` 若报本机版本与清单不符，装成清单版本或经评审更新清单，**不要静默改断言**。

## 3. 桌面应用构建与真机验证

- 前端产物：`pnpm --dir src build`；桌面/daemon：`cargo build --release`（`src-tauri/`，desktop crate 产出 `maestro-desktop`，同二进制 `--daemon` 为后台权威进程）。
- **真机证据驱动**：`scripts/client_harness.py` 自动完成构建→签名→拉起真实客户端→axctl 读屏/按键→截图→`gate.json`；键盘注入源码 `scripts/keyctl.swift`（swiftc 编译）。多机共享编译缓存用 `bash scripts/build_env.sh --export`（统一 `CARGO_TARGET_DIR`）。
- Windows 安装包：`deploy/windows/build-installer.ps1`（bundle override 产 MSI，per-user、`MSIINSTALLPERUSER=1`、不弹 UAC）；冒烟 `smoke-install.ps1` / `smoke-uninstall.ps1`。
- 更新包工具链：`scripts/build-update-pack.py` / `verify-update-pack.py` / `dev-update-server.py`。

## 4. CI 做什么

`.github/workflows/ci.yml` 共 6 个 job：`toolchain` / `rust` / `node` / `sql` / `yaml_json` / `doc_guards`。每个 `run:` 步骤与 `ops/ledger/ci-plan.json` 一一对应（17 个验证步骤），`scripts/ci_plan_sync.py` 强制一致；`continue-on-error` / `if: false` 一律失败；只有两条精确名字的 `setup:` 步骤豁免。`REQUIRED_STEPS` 锚定集防止"两边同时删步骤"的静默逃逸（2026-12-28 基线重置：task_readiness/client_validation/case_library 锚定退役，换入 launch_gates + installer_smoke）。

`ci-plan.json` 是步骤清单，不是"远端 CI 已跑过"的证据；远端未跑必须记 NOT_RUN。

## 5. 常见失败与处理

| 现象 | 原因 | 处理 |
|---|---|---|
| `cargo clippy -D warnings` 失败 | 新代码带 lint 警告 | 修代码，不要关闭 lint |
| `pnpm install --frozen-lockfile` 失败 | lockfile 与 package.json 不一致 | 重新 install 并提交 lockfile |
| `ci_plan_sync` 报 step 不一致 | 改了 workflow 没同步 ci-plan.json | 同步两处（有意设计的强耦合） |
| `check_toolchain` 报版本不符 | 本机工具链与清单不一致 | 装成清单版本，或经评审更新清单 |
| `rules_lifecycle --verify` 失败 | 改了 `.rules/` 没重算索引 | `python3 scripts/rules_lifecycle.py --sync` |
| `check_licenses` 报白名单外许可 | 新增依赖未登记 | 更新 NOTICE 与白名单断言，同一提交 |
| `test_rules_contract` 报规则集漂移 | 改了 `.rules/` 或线上节点 token 未同步 | 更新 `.rules/feishu-cli.md` 映射并重算索引哈希 |

## 6. 已知边界（诚实说明）

- Windows per-user 安装端到端实机验证欠跑（本机 macOS 无 Windows 宿主，`UNSUPPORTED`）；原型 104 条断言复跑 `BLOCKED` / 运行时 `NOT_TESTED`。2026-12-29 起两项验收责任移交 `I8-T04`/`DP-08`（线上 `00 现状盘点` §2、`02 迭代规划与映射` §11.3），不删项、不标 PASS。
- ACP Session Resume / Permission / Cancel 三项 `UNSUPPORTED`、错误恢复 `BLOCKED`（I0-T02 缺口补测定性，零 Client PASS），缺口清单移交 `I5-T04`/`DP-05`（线上 `02 迭代规划与映射` §11.3）。
- `scripts/check_toolchain.py` 依赖 `ops/ledger/toolchain-versions.json` 的 `workspace_members` 字段；如报该键缺失按 `PCR-RULING-2026-12-29.md` DP-02 PCR-4 补回清单字段，不改脚本与 pin。
- 自动更新引擎已实现，发布通道未接。
- 历史证据包已下线：受控内容经 tag `baseline-reset-pre` 取回；根证据归档包见线上 `04 历史压缩总结` §6.2 与 `.rules/README.md`。