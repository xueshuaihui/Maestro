# M0 迭代会话记录（MVP 窄闭环 + 持久化）

MODE=EVENT @ b043f4d0f6a3426a111caa1035272ebb07fb6d05a67c12e1b53b2 2026-12-16T15:03:00Z | machine=dev-machine-a | workstations=2 | tier_c_client_gate=lightweight-3step (PLAN-002 v2.0.0)

> 本迭代以 `docs/13`（PLAN-002 v2.0.0）轻量 3 步流程为准：构建 + 真实客户端演示 + 冒烟回归。
> `AGENT_EXECUTION_GUIDE.md` 与 `docs/41`–`47` 的六门全绿 / 独立 CR-QA-ClientVerifier / 新 SHA 全量重跑条款在 M0–M3 暂停适用（D-RPLAN-001）。
> 状态载体：M0 按天能力清单（本文件）+ `.maestro/project-bootstrap.yaml`；旧 `docs/tasks/tasks.yaml` 的 I1.x 任务保持 backlog 原状，不可手编（`# GENERATED` 投影视图）。

## 1. 当前状态一览

| 字段 | 值 |
|---|---|
| 迭代 | M0（当前唯一活跃迭代） |
| 项目状态 | `active_iteration_status: paused`（D-RPLAN-001，基线 b043f4d 已落地） |
| 路线 | `PROJECT_BOOTSTRAP → I0.1 → M0 → M1 → M2 → M3 → V1.0 → I1.9 → I2.0` |
| 流程 | PLAN-002 v2.0.0 轻量 3 步（构建 / 真机演示 / 冒烟回归） |
| 当前日 | D2（2026-12-17 计划量，2026-12-16 当晚提前完成）—— 已完成 |
| 下一个 | D3（2026-12-18，周五）—— 本机 CLI 扫描 |

## 2. M0 按天进度（PLAN-001 §2）

| 日 | 日期 | 增量 | 状态 | 证据 |
|---|---|---|---|---|
| D1 | 2026-12-16 | 规划冻结 + 确认本机可用 CLI 并记录版本/发现路径 | **DONE** | 本文件 §3；基线 b043f4d 的 `active_iteration_status: paused` |
| D2 | 2026-12-17 | 桌面壳可启动：Tauri 主窗口启动/退出、显示版本号 | **DONE**（12-16 当晚提前） | 本文件 §4；真机 harness exit 0，gate `real_client_operation: PASS`，截图 `evidence/client_harness/M0-D2/screenshots/diagnostics.png`（gitignored，本机留档） |
| D3 | 2026-12-18 | 本机 CLI 扫描：扫描 PATH 与常见安装目录，列出 ≥1 CLI | PENDING | — |
| D4 | 2026-12-21 | SQLite 持久化底座：三张最小表 + 迁移 | PENDING | — |
| D5 | 2026-12-22 | UI 手动建需求：表单创建 Work Item | PENDING | — |
| D6 | 2026-12-23 | 真实分发一次：选需求 + 选 CLI，经 ACP 送一条真实 prompt | PENDING | — |
| D7 | 2026-12-24 | 回收结果：取回输出与终态写回 SQLite，UI 展示 | PENDING | — |
| D8 | 2026-12-25 | 最简任务看板：三列状态可切换并持久化 | PENDING | — |
| D9 | 2026-12-28 | 端到端串通 + 一条冒烟脚本 | PENDING | — |
| D10 | 2026-12-29 | M0 验收 Demo + 回顾，冻结 M1 排期 | PENDING | — |

## 3. D1 演示增量与证据（2026-12-16）

### 3.1 验收标准（PLAN-001 §2 D1）
- [x] 项目状态为 `paused` —— 基线提交 `b043f4d` 的 `.maestro/project-bootstrap.yaml:7` 已落地，`state_project --check` 与 `test_main_branch_claim_protocol.py` 均 exit 0。
- [x] 本机 CLI 版本实测记录 —— 见 §3.2、§3.3，本文件落地后完成。

### 3.2 本机可用 CLI 实测（真实命令输出）

| CLI | 版本 | 可执行文件 | 发现来源 | ACP 能力 |
|---|---|---|---|---|
| codebuddy（别名 cbc） | `2.189.0` | `/Users/xuesh/.local/bin/codebuddy` → `/Users/xuesh/.local/share/codebuddy/versions/2.189.0/codebuddy` | PATH（`command -v`）+ `~/.local/bin` | `--acp`（stdio / ndJsonStream 默认）、`--acp-transport stdio\|streamable-http`、`--permission-mode` 支持 ACP |

实测命令与结果：
- `codebuddy --version` → `2.189.0`
- `command -v codebuddy` → `/Users/xuesh/.local/bin/codebuddy`
- `ls -l` → 符号链接指向 `versions/2.189.0/codebuddy`
- `codebuddy --help` → 含 `--acp`（stdin/stdout ndJsonStream）、`--acp-transport`、`--serve`（ACP over HTTP SSE）等标志

未在 PATH 发现：doubao、dbx、claude、codex、cursor-agent（本轮记录为 absent，不作为 M0 的 ≥1 CLI 来源）。
M0 的"≥1 个本机 CLI"由 codebuddy 满足（D3 扫描入列表）。

### 3.3 本机工具链实测（BUILD.md §1 对照）

| 工具 | 要求 | 实测 | 结论 |
|---|---|---|---|
| rustc / cargo | 1.98.1 | 1.98.1 / 1.98.1 | 一致 |
| node | 22.23.4（>=22） | 22.23.4 | 一致 |
| pnpm | 12.5.1 | 12.5.1 | 一致 |

桌面壳现状（D2 输入）：`src-tauri/desktop/` 骨架已存在（main.rs / lib.rs / tauri.conf.json / Cargo.toml 等）；`tauri.conf.json` 当前 `version: 0.1.0`、`bundle.targets: msi`（Windows 目标，D2 在 macOS 需确认启动路径与版本号展示）。

## 4. D2 演示增量与证据（2026-12-16 当晚，提前于 12-17 计划日）

D2 验收（PLAN-001 §2）：真实窗口截图 + 版本号可读。证据来自 `scripts/client_harness.py` 真机链路（非 mock、非 API-only）。

### 4.1 轻量 3 步流程结果（PLAN-002 §5）

| 步骤 | 命令/方法 | 结果 |
|---|---|---|
| 构建 | `pnpm install --offline --frozen-lockfile` → `pnpm build` → `cargo build --release`（共享 `CARGO_TARGET_DIR=~/.maestro/cargo-target`）→ `codesign` | 四步 exit 0；前端 3159 modules built in 8.38s，桌面 `Finished release in 59.91s` |
| 真机演示 | 启动真实 `maestro-desktop`（pid 16512）→ swiftc 现场编译 axctl → `AXWindow` 等待 → AXPress `Dev / Diagnostics` → AX 文字读回 → `screencapture` | 窗口 `AXWindow T=[Maestro Desktop Client]` 出现；读回 `Version=0.1.0`、`Commit=a9c7f0b5…`、`Data Source=TAURI_IPC_REAL`、`Mock Mode=DISABLED`；截图有效 PNG 3584×2240 / 6788755 bytes |
| 冒烟回归 | `gate_record` 校验 `gate.json` 的 `real_client_operation` | `verdict=PASS`，scenarios=[CLIENT-SMOKE-01]，screenshots=[diagnostics.png]；进程清理 `residual=false` |

### 4.2 关键实测数值

- harness `exit_code=0`，`head=a9c7f0b51245efaba97b6a4fc3d0ede1ea114ca3`（= 当前 main HEAD，二进制内嵌 commit 与 GUI Commit 双向匹配）。
- 构建决策：`mode=auto`，因缓存戳 commit `f2868f3c` ≠ head 且 rustc/node 变化而重建；重建后 `build_stamp.commit` 与 head 一致。
- 计时：`build 72.12s / launch 4.45s / steps 1.58s / total 86.85s`。
- `axctl` 来源：`embedded Swift compiled on site via swiftc`（本机无预装 axctl，但脚本现场编译，非 mock）。
- 版本号说明：Build identity 区 `Version=0.1.0` 已在真机窗口直接可读，满足 D2"显示版本号"；`Product Version=pending` 是因 CLIENT-SMOKE-01 场景未点 `Invoke system.getVersion` 按钮，不影响 D2 验收（该按钮验证留给 D6 分发日）。

### 4.3 证据引用（本机留档，gitignored）

- `evidence/client_harness/M0-D2/harness-report.json`（完整报告）
- `evidence/client_harness/M0-D2/gate.json`（门判定）
- `evidence/client_harness/M0-D2/screenshots/diagnostics.png`（真机窗口截图）
- `evidence/client_harness_M0-D2_run.log`（本次运行 stdout JSON）

## 5. 已接受 / 拒绝的决策

| 决策 ID | 级别 | 结论 | 依据 |
|---|---|---|---|
| D-RPLAN-001 | 维护者决策 | 已接受（基线落地） | `docs/iterations/REPLAN-2026-12-16-session.md` |
| M0-D1-CARRIER | D0（可逆执行细节） | 状态载体 = 本会话记录 + bootstrap；不改 `tasks.yaml`（`# GENERATED` 投影视图，手编会破坏 `state_project --check`） | PLAN-002 §4；AGENT_EXECUTION_GUIDE §8 |
| M0-D2-EARLY | D0（可逆排期细节） | D2 计划日 12-17，因 12-16 当晚工具链与真机链路均已就绪，提前完成并留证；不降低验收标准 | PLAN-001 §2（Slip 顺延不降标准；提前完成同理不降标准） |

## 6. 已知问题 / 下一日待办

- 已知问题：无阻断项。
  - `tauri.conf.json` 的 `bundle.targets=msi`（Windows）尚未覆盖 macOS 安装包；D2 验收是"窗口可启动 + 版本号可读"，已在真机通过；可安装性属 M0 能力 #1 的安装包维度，留待后续 macOS bundle 配置时处理，不阻塞 D2。
  - SHA256SUMS 中 `tasks/tasks.yaml` 校验和失配是基线既有问题（父提交 `afa8f745` 即存在：记录 `9da553b…` vs 实际 `96e327c…`），非本迭代引入，本迭代不改该投影视图。
- D3 待办：本机 CLI 扫描——扫描 PATH 与常见安装目录，让资源列表出现 ≥1 个真实 CLI（D1 已确认 codebuddy 2.189.0 在 `~/.local/bin`）。复用已有 `cli.scan`/`cli.list` 命令与 discovery 管道，留真机列表证据。
- codebuddy 的 ACP 握手实测（`--acp` initialize）推迟到 D6 真实分发日。
- Slip 记录：无（D2 为提前完成）。
