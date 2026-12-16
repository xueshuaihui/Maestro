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
| 当前日 | D1（2026-12-16，周三）—— 已完成 |
| 下一个 | D2（2026-12-17，周四）—— 桌面壳可启动 |

## 2. M0 按天进度（PLAN-001 §2）

| 日 | 日期 | 增量 | 状态 | 证据 |
|---|---|---|---|---|
| D1 | 2026-12-16 | 规划冻结 + 确认本机可用 CLI 并记录版本/发现路径 | **DONE** | 本文件 §3；基线 b043f4d 的 `active_iteration_status: paused` |
| D2 | 2026-12-17 | 桌面壳可启动：Tauri 主窗口启动/退出、显示版本号 | PENDING | — |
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

## 4. 已接受 / 拒绝的决策

| 决策 ID | 级别 | 结论 | 依据 |
|---|---|---|---|
| D-RPLAN-001 | 维护者决策 | 已接受（基线落地） | `docs/iterations/REPLAN-2026-12-16-session.md` |
| M0-D1-CARRIER | D0（可逆执行细节） | 状态载体 = 本会话记录 + bootstrap；不改 `tasks.yaml`（`# GENERATED` 投影视图，手编会破坏 `state_project --check`） | PLAN-002 §4；AGENT_EXECUTION_GUIDE §8 |

## 5. 已知问题 / 下一日待办

- 已知问题：无阻断项。codebuddy 的 ACP 握手实测（`--acp` initialize）推迟到 D6 真实分发日，D1 只登记能力与发现路径。
- D2 待办：确认 `src-tauri/desktop` 在 macOS 可编译启动；主窗口显示版本号；在 `tauri.conf.json` 处理跨平台 bundle 目标（当前仅 `msi`）；留真机窗口截图 + 版本号可读证据。
- Slip 记录：无。
