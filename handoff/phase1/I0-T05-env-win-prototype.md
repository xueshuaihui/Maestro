# I0-T05 环境 pin 对齐与 Windows / 原型补测（实测核验报告）

| 字段 | 值 |
|---|---|
| 任务卡 | `I0-T05`「环境 pin 对齐与 Windows / 原型补测」（todo_id: `rPKwmY`） |
| 执行实例 | `IMP-I0T05-01`（Implementer，环境对齐与补测执行；非审核者） |
| 绑定 HEAD SHA | `fe57c26bc36425558eb29783ad268edbfaa82316`（`main`，工作区干净） |
| 被测仓库 | `/Users/xuesh/www/Maestro` |
| 本机环境 | `Darwin 25.6.0` / `macOS 26.6.2` / `x86_64`；`node v22.23.4`、`Python 3.13.12` |
| 事实来源 | 仓库 `BUILD.md`、`ops/ledger/toolchain-versions.json`、`scripts/check_toolchain.py`、`deploy/windows/`、`prototype/web/`、`.rules/engineering.md`；飞书 `00 现状盘点`（`OKENdwrRHopVlkxgX3ocWEJLnNe`）、对齐稿（`S2ZDwsma8ig2FGkXn4XcrdGJnpd`） |
| 硬边界 | 未写业务代码、未改冻结清单/契约/迁移/守卫/CI/规则、未提交 git、未改线上飞书文档、未操作系统看板；仅产出本报告，等待主 agent 另派独立 Reviewer 复核 |

## 1. 三项状态总览

| # | 派发项 | 状态 | 关键读数 |
|---|---|---|---|
| ① | node pin `22.23.2→22.23.4` 或经评审更新清单 | **PASS**（pin 本身已对齐）；附 `scripts/check_toolchain.py` **FAIL** | 本机 `node v22.23.4` == 清单 `22.23.4`；但守卫脚本因清单缺 `workspace_members` 键抛 `KeyError`，exit 1 |
| ② | Windows per-user 安装端到端补测 | **UNSUPPORTED** | macOS 宿主，无 Windows 实机 / `pwsh` / `powershell.exe` / `.msi`；本次本机实机验证无 Windows 环境，`.github/workflows/release.yml:39-41` 的 `build-windows`（`windows-latest`）未执行、不构成本机实机证据 |
| ③ | 新原型 104 条断言复跑 | **BLOCKED**（复跑 `NOT_TESTED`） | 仅 `prototype/web/README.md:115` 文案声称；无断言脚本/清单、无 Playwright 依赖与浏览器，无法得出通过/失败条数 |

## 2. ① node pin 与工具链守卫

### 2.1 实测命令与输出摘要

| 命令（cwd = 仓库根） | 实测输出摘要 |
|---|---|
| `git rev-parse HEAD && git status --short` | `fe57c26bc36425558eb29783ad268edbfaa82316`，工作区无输出（干净） |
| `node -v` | `v22.23.4` |
| `python3 scripts/check_toolchain.py` | `Traceback ... File ".../scripts/check_toolchain.py", line 74, in main: declared = manifest["workspace_members"]` → `KeyError: 'workspace_members'`，`EXIT=1` |
| 逐项只读比对（按清单解析本机版本） | 见下表，5 项 pin 全匹配；`"workspace_members" in manifest: False` |

### 2.2 pin 版本比对（`ops/ledger/toolchain-versions.json:5-11`）

| 工具 | 清单 pin | 本机实测 | 比对 |
|---|---|---|---|
| `rustc` | `1.98.1` | `rustc 1.98.1 (48a229cea 2026-09-01)` | PASS |
| `cargo` | `1.98.1` | `cargo 1.98.1 (797e8a9bc 2026-08-05)` | PASS |
| `node` | `22.23.4` | `v22.23.4` | **PASS** |
| `pnpm` | `12.5.1` | `12.5.1` | PASS |
| `typescript` | `5.9.3` | `src/node_modules/typescript/package.json` = `5.9.3` | PASS |

- `BUILD.md:30` 与 `ops/ledger/toolchain-versions.json:8` 均为 `22.23.4`，无需变更清单或 CI pin。
- 飞书 `00 现状盘点` §2 的「本机 node 22.23.2 与 pin 22.23.4 不符」是审计对象 `a35870d`（2026-12-28）的历史快照，**不是 HEAD `fe57c26b` 的现状**；现状为已对齐（PASS）。
- **独立风险（FAIL）**：`scripts/check_toolchain.py:74` 硬索引 `manifest["workspace_members"]`，而清单自 `99d4cee9` 迁入 `ops/ledger/` 起无该键；脚本在任何版本比对输出前即异常退出，`ops/ledger/ci-plan.json` 的 toolchain 步骤 `verify pinned toolchain manifest` 在 HEAD 上无法 PASS。按硬边界未改动清单或脚本，建议由主 agent 走评审/Plan Change Request 裁决补齐清单 `workspace_members` 字段（与 `src-tauri/Cargo.toml` 成员一致）或修订脚本读取方式，并另派独立 Reviewer 复核。

## 3. ② Windows per-user 安装端到端

| 检查 | 实测命令 / 结果 |
|---|---|
| 宿主 OS | `uname -a` → `Darwin bogon 25.6.0 ... x86_64`；`sw_vers` → `macOS 26.6.2` |
| PowerShell 可用性 | `which pwsh powershell.exe` → `pwsh not found` / `powershell.exe not found` |
| 实机脚本入口 | `deploy/windows/build-installer.ps1`、`smoke-install.ps1`、`smoke-uninstall.ps1`、`wix/main.per-user.wxs`、`tauri.bundle.override.json`（均存在，但未执行） |
| 现成 MSI 产物 | `find deploy/windows -iname "*.msi" -o -iname "*.sha256"` → 无输出 |
| CI / Release Windows runner | `.github/workflows/ci.yml` 确无 Windows job（全部 `runs-on: ubuntu-latest`）；但 `.github/workflows/release.yml:39-41` 存在 `build-windows` job（`name: Build Windows MSI (x64)`，`runs-on: windows-latest`，由 `v*` tag push 触发），本次未执行、不构成本机实机证据 |

**判定：`UNSUPPORTED`**。本次本机实机验证无 Windows 环境且 `.github/workflows/release.yml:39-41` 的 `build-windows` job 未执行、不构成本机实机证据；真实 Windows x64 环境（MSVC Build Tools 2022、WebView2、WiX/NSIS 缓存）与 MSI 产物均缺失，既不编造也不模拟 Windows 安装/首启/卸载/per-user 数据目录结果。

| 辅助证据（不构成实机 PASS） | 结果 |
|---|---|
| `python3 tests/test_installer_smoke.py` | `PASS: installer smoke guard (0 failing)`（15 项离线结构守卫，脚本自述 "NEVER runs a GUI, msiexec, cargo or tauri"） |

## 4. ③ 新原型 104 条断言复跑

| 定位项 | 实测证据 |
|---|---|
| 104 条断言真实来源 | 仅 `prototype/web/README.md:115` 文案：「使用 Playwright（Chromium）对构建产物执行了 104 条断言（74 条功能交互 + 30 条响应式布局）……全部通过」；`00 现状盘点` §2 亦标注「其 README 声称 104 条 Playwright 断言（本轮未复跑，NOT_TESTED）」 |
| 断言脚本 / 清单 | 仓库内无 Playwright 测试脚本或断言清单：`prototype/web/package.json` 仅 `dev`/`build`/`preview`，无 `test` 与 `playwright` 依赖；全仓 `playwright`/`104` 检索仅命中 README 文案 |
| 运行依赖 | `ls prototype/web/node_modules` → `No such file or directory`；`npx --no-install playwright --version` → `npm error ... missing packages ... ["playwright@1.66.1"]`；无本地浏览器缓存（`/Users/xuesh/.cache/ms-playwright` 不存在） |
| 前序会话工作区核对 | `/Users/xuesh/WorkBuddy/2026-12-28-22-45-41/` 仅 4 个文件（`I0-T04-handoff-gap.md` 与 3 个 memory），无断言脚本或执行证据；未复用旧结论 |

**判定：`BLOCKED`（复跑动作 `NOT_TESTED`）**。由于 104 条断言的脚本/清单与 Playwright 依赖在本机均缺失，无法复跑，也不得给出通过/失败条数或沿用 README 的历史声称。

## 5. 对 DP-08 / I8-T04 的输入结论与阻塞建议

| 对象 | 输入结论 | 阻塞与建议 |
|---|---|---|
| `DP-08`（MVP 端到端整合与发布验证方案） | node/pnpm/rustc/cargo/typescript 全部 pin 已在 HEAD `fe57c26b` 对齐；`check_toolchain.py` 读数 FAIL 为清单-脚本字段漂移，属发布前置风险 | 方案中不得假设工具链守卫全绿；须把 `workspace_members` 清单/脚本对齐列为前置修复项并绑定新 HEAD 复跑，且把 Windows 实机执行环境列为显式风险与资源前置 |
| `I8-T04`（部署升级验证、回归与 MVP 发布材料） | Windows per-user 端到端在 macOS 上 `UNSUPPORTED`，仅有离线静态守卫 PASS；新原型 104 断言 `BLOCKED` | ① 必须安排真实 Windows x64 宿主，按 `deploy/windows/README.md` 跑 `build-installer.ps1` → `smoke-install.ps1` → `smoke-uninstall.ps1` 并留存 MSI SHA256 与实机证据（绑定发布候选 HEAD），此前该项不得标 PASS；② 若 104 条断言需作为交互基线证据，须先补齐可复跑脚本与 Playwright 依赖，或由主 agent 书面裁定 README 数字仅为历史声明、不作验收门 |
| 飞书 `00 现状盘点` / 三态回填 | 「node 22.23.2 不符」已过时；Windows 端到端与 104 断言仍为未通过 | 由主 agent 在独立 Reviewer 复核后统一回填现状数字；本 Implementer 不修改线上文档、不操作看板状态 |

> 本报告中全部读数对应被测 HEAD `fe57c26bc36425558eb29783ad268edbfaa82316`；任何修复后须以新 SHA 重跑受影响项，旧读数不得顶替。
