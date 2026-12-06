# PCR-001 — 工具链固定机制变更（D-K9 转正式计划变更）

| 字段 | 记录 |
|---|---|
| PCR ID | `PCR-I1.1-001-001` |
| 任务 | `TASK-I1.1-001` |
| 决策编号 | `D-K9` |
| 决策级别 | **D2（计划/契约变更）** —— 依 `docs/42_任务细化决策分级与人类审批边界.md:66` |
| 提出 | Fix Implementer（实现期发现，原以「计划期新增决策」记于 ledger） |
| 审批人 | 项目维护者（dev-machine-a 人类维护者） |
| 审批日期 | 2026-12-06 |
| 审批结论 | **批准**：保留删除 `rust-toolchain.toml`，以 CI 固定 + 运行时断言承担版本固定，并按本文件补正计划/卡片/账本记录 |
| 冻结基线 | 计划文件由 claim PR `d60e8fc`（`freeze DoR plan artifacts`）冻结于 `594b45c` |
| 批准记录载体 | `iterations/I1.1-session.md` 的「执行期计划变更（D2，已批准）」节 |
| 状态 | `APPROVED` / `APPLIED` |

## 1. 变更内容

| 项 | 变更前（冻结计划原文） | 变更后（已批准） |
|---|---|---|
| 版本固定载体 | 交付 `src-tauri/rust-toolchain.toml` 锁定 `1.98.1` | **不交付** `rust-toolchain.toml` |
| CI 侧固定 | 未规定 | `dtolnay/rust-toolchain@1.98.1` 显式固定 action 版本 |
| 本地/运行时断言 | 无 | `scripts/check_toolchain.py` 断言机器**实际**版本 == `toolchain-versions.json` 清单值，作为 CI 必跑步骤 |
| MSRV 表达 | 无 | `src-tauri/Cargo.toml` 的 `rust-version = "1.98"` 作下限声明 |

## 2. 事实依据（实测，非推断）

- 交付 `rust-toolchain.toml`（`channel = "1.98.1"`）时，rustup 在**每次** `cargo` 调用前都会尝试安装独立于 `stable` 的 `1.98.1-x86_64-apple-darwin` 工具链。
- 本机网络条件下实测：`rustup toolchain install 1.98.1 --component rustfmt --component clippy --profile minimal` 运行 **37 分 40 秒**后失败，报 `failed to install component: 'rustfmt-preview-x86_64-apple-darwin', detected conflict: 'bin/cargo-fmt'`；期间仅取得约 53 MB 且缺 `rustc` 组件。
- 直接后果：实现者与任一 verifier 的每次本地复现都会在第一次 `cargo` 调用处挂起，使 AC-01/AC-02 的本地复现不可执行。
- 补充事实：本机 `stable` 工具链本就是 `1.98.1`（`rustfmt 1.9.0-stable`、`clippy 0.1.98` 均已安装），即「装哪个」与「在跑哪个」不一致，而 `check_toolchain.py` 断言的是后者。

## 3. 备选方案与被否理由

| 方案 | 结论 | 理由 |
|---|---|---|
| A. 保留 `rust-toolchain.toml`，各机预装 1.98.1 | 否 | 每台机器首次需下载完整工具链；本机已实测失败一次，且失败点在 rustfmt 组件冲突而非网络单因，不具备可重复性保证 |
| B. `rust-toolchain.toml` 但 `channel = "stable"` | 否 | 不表达任何版本固定，等于把交付物「固定 Rust 版本」降级为空声明，比方案 A 更差 |
| C. 双轨：仓库不放文件，CI action 固定 + 脚本断言实际版本（**采纳**） | 是 | 使「装哪个」变成强制校验的「在跑哪个」；CI 与本地共用同一条断言；无额外下载成本 |

## 4. 影响与残余风险

- **收益**：本地与 CI 的版本一致性由可执行断言保证（`check_toolchain.py` 为 ci-plan 步骤之一，漂移即红），而非依赖工具链文件的隐式行为。
- **残余风险 R-07**：本地开发者可在未运行 `check_toolchain.py` 时用更高版本编译。缓解：该脚本是 CI 必跑步骤；`BUILD.md` §2 把它排在 `cargo` 命令之前；`rust-version = "1.98"` 提供编译期下限。
- **不改变的边界**：`rust-version` 是 MSRV 下限，不能阻止 1.99 编译，不得据此宣称「本地版本已强制固定」。任何文档不得把 D-K9 表述为等价于 `rust-toolchain.toml`。
- **对本任务验收的影响**：AC-01「干净 clone 可按 README/BUILD.md 构建」不受影响——干净 clone 只需机器上有满足 `rust-version` 的工具链 + `pip` 依赖，不触发任何工具链下载。

## 5. 可逆性

完全可逆：新增 `src-tauri/rust-toolchain.toml` 一个文件、回退 `Cargo.toml` 的 `rust-version`、删除 `check_toolchain.py` 及其 ci-plan 步骤即可。无数据迁移、无对外契约变化、不影响任何 IPC/Schema/状态机。

## 6. 记录落点（本 PCR 的落地清单）

| 文件 | 落点 |
|---|---|
| `iterations/i1.1/TASK-I1.1-001/TASK-EXECUTION-PLAN.yaml` | `decision_briefs` 追加 `D-06`（D2 计划变更记录）；并更正 `WP-002.acceptance_criteria` 中「`../.github/workflows/` 仅含 `ci.yml`」为「`ci.yml` + `README.md`」 |
| `tasks/cards/TASK-I1.1-001.md` | Kickoff 决策节追加 `D-K9` 条目（含审批路径与本 PCR 引用） |
| `iterations/I1.1-session.md` | 「Execution Notes」追加执行期计划变更记录 |
| `iterations/PROJECT_BOOTSTRAP-ledger.md` | 原「计划期新增决策 D-K9」表述更正为「实现期计划变更 D-K9（PCR-001 已批准）」 |
| `BUILD.md` / `evidence/summary.md` | 引用本 PCR 编号，明确残余风险 R-07 |

## 7. 边界声明

本文件是**决策记录**，不是验证证据：它不改变 `TASK-I1.1-001` 的 `status`，也不构成任何 Gate 的通过结论。CR/QA/客户端门仍须由独立角色在新 Head SHA 上重跑。
