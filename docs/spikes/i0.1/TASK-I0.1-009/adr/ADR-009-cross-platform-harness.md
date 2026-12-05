# ADR-009 — Cross-platform Spike Client Harness (Windows primary, macOS preserved)

Status: Draft
Date: 2026-12-06
Deciders: Desktop Implementer (author); Tech Lead (sign-off owner, NOT signed here); TASK-I0.1-008 (consolidation owner)
Scope: TASK-I0.1-009 — copy of the TASK-I0.1-001 harness into `spikes/i0.1/TASK-I0.1-009/client-harness/`
Supersedes: none (draft input for TASK-I0.1-008 and the formal ADR set)

## 1. 背景 (Context)

DOC-044 §6 要求"每个迭代只有一个候选客户端"，但 DOC-044 §9 / D-14 又要求按执行平台选择 Harness：机 A（macOS）使用 TASK-I0.1-001，机 B（Windows）使用本任务的 009 Harness。两个独立 Harness 同时存在，与"单一候选客户端"的表述存在张力。D-14 选择了 Option 1：把 002/003/007 的 `client_validation.entrypoint` 改指 009，schema 的 `entrypoint` 单值约束使 Option 2（并列双入口）不可行。

I0.1 是技术 Spike，禁止把试验代码写入生产 `src/`、`src-tauri/`。001 的 Harness 在 Windows 上无法编译/运行：`libc::kill/getppid/SIGTERM`、`/usr/bin/open`、`bundle.targets=["app"]`、`install.sh` 安装 `.app`。因此 009 以**复制 + 平台抽象**方式演进，绝不修改 001（该目录 diff 必须为零）。

## 2. 约束 (Constraints)

- 写入范围仅 `spikes/i0.1/TASK-I0.1-009/`；001 零改动，基线 `e48b655d0e1896ac1a230d44e3c332c6b0d24a1d`。
- 执行机：Windows 10.0.26200 x86_64，WebView2 158.0.4370.61；Rust 1.100.1；MSVC Build Tools + Windows SDK；`x86_64-pc-windows-msvc` target。
- Tauri v2 + NSIS per-user（`currentUser`），不写 HKLM、不提权；安装包未签名。
- 所有客户端 PASS 只能由独立 `client_operation_verifier` 出具；Implementer 自测一律 `NOT_TESTED`。
- macOS 端到端回归在本机不可执行：只能记 `UNSUPPORTED`，需维护者批准；机 A 必须在本 PR Head SHA 上派发并归档 `evidence/macos-regression/<run-id>/index.json`。

## 3. 候选方案 (Alternatives)

| # | 方案 | 优点 | 缺点 / 结论 |
|---|---|---|---|
| A | 原地改造 001 共用一份 Harness | 单一候选、无复制漂移 | 违反 001 零改动与 Spike 隔离；Windows 配置会破坏 macOS 产物，否决 |
| B | 复制 001 到 009 并引入共享平台抽象层 | 001 原样保留；Windows 可构建/安装；差异集中一处 | 双 Harness 需独立修复同步（R-08），接受并由 D-14 授权 |
| C | Option 2：schema 增加并列 entrypoint | 两个平台同时登记 | `client-validation.schema.json` 为 `additionalProperties:false` 且 `entrypoint` 单值，需改正式契约，否决 |
| D | 只在机 B 复用机 A 的 macOS 结果 | 省事 | 伪造跨 OS 证据，违反 DOC-040/044 与卡片 AC-03，否决 |

## 4. 决策 (Decision)

1. 采用方案 B：bundle id `com.maestro.spike.i0.1-009`，产品名 `Maestro Spike Harness I0.1-009`，窗口标题含 `TASK-I0.1-009`；macOS `install.sh` 路径原样保留（仅加 Windows 平台守卫 exit 2）。
2. 平台抽象层 `src-tauri/src/platform.rs`：liveness / parent watchdog / identity+terminate / app-data / atomic replace / reveal 全部 `#[cfg]` 分流。Windows 使用 `windows-sys` Win32（OpenProcess、GetProcessTimes、QueryFullProcessImageNameW、TerminateProcess、ToolHelp、MoveFileExW、`explorer.exe /select,`）；Unix 保留原 `ps`/`SIGTERM`/`open` 语义。
3. D-15：Windows argv 身份因无 WMI 降级为 exe 路径 + 进程启动时间；在平台矩阵记 `argv_identity: UNSUPPORTED`，并交 G-SEC 评审信号边界。
4. D-16/D-18：基座配置去掉 macOS 专属 bundle 段；`tauri.windows.conf.json` 产出 NSIS `currentUser` + `embedBootstrapper`，`tauri.macos.conf.json` 保留 `app`/ad-hoc/minimumSystemVersion。安装/卸载脚本仅操作 HKCU 与 `%LOCALAPPDATA%`。
5. "单一候选客户端"张力处理：I0.1 的"候选"是**按执行平台选择**的能力集合，不是单一二进制；机 A/机 B 的 Gate 证据必须各自绑定自己的 PR Head SHA，TASK-I0.1-008 汇总时不得把跨平台结果合并成一次 PASS。
6. ADR 落点：本草案留在 009 的 `adr/`；Tech Lead 签署、008 汇总；009 不自签。

## 5. 后果 (Consequences)

正面：机 B 可在本机构建、安装并通过真实窗口执行客户端 Gate；001 保持零改动；平台差异集中在 `platform.rs` 与窗口内 "Porting & Regression" 卡片，验证者能逐行点击观察实测值。

负面/风险：双 Harness 存在复制漂移（R-08）——001 后续修复必须另开 CR/依赖任务镜像到 009；未签名安装包需人工放行 SmartScreen；Windows 身份弱于 macOS；macOS 回归为 `UNSUPPORTED` 而非 PASS；系统级安装/升级、多 OS 矩阵、自动更新均 `NOT_TESTED`/`UNSUPPORTED`。

## 6. 验证证据 (Verification evidence)

| 断言 | 证据位置 | 状态 |
|---|---|---|
| 平台抽象 Windows 单测 | `evidence/SUMMARY.md`（cargo test/clippy 命令与退出码） | 见该文件，不代替客户端 Gate |
| 001 目录零改动 | `evidence/zero-diff-attestation.txt` + Platform 页 Refresh provenance | 实测命令输出 |
| Windows 安装→首启→卸载 | `client-scenario.yaml` 场景 01 + `evidence/windows/<run-id>/` | NOT_TESTED（独立 verifier） |
| macOS 端到端回归 | `evidence/macos-regression/<run-id>/index.json` | UNSUPPORTED（待机 A 派发 + 维护者批准） |
| ADR-009 签署 | 本文件末签署段 | 未签署（Tech Lead 负责） |

## 7. 复现前置条件 (Reproduction preconditions)

```bash
export PATH="$HOME/.cargo/bin:$PATH"
export RUSTUP_DIST_SERVER=https://rsproxy.cn RUSTUP_UPDATE_ROOT=https://rsproxy.cn/rustup
cd docs
export RUSTUP_TOOLCHAIN=stable-x86_64-pc-windows-msvc
pnpm --dir spikes/i0.1/TASK-I0.1-009 build:win
powershell -NoProfile -ExecutionPolicy Bypass -File spikes/i0.1/TASK-I0.1-009/client-harness/install.ps1 -DryRun
```

## 8. 参与角色 (Participants)

- 提案 / 实现：Desktop Implementer（TASK-I0.1-009）
- 计划与决策分级：Task Planner（D-14..D-18，WP-005 为 D2 人工审批）
- 待签署：**Tech Lead**（批准范围、UNSUPPORTED 清单）；独立 Code Reviewer / QA / Client Operation Verifier；TASK-I0.1-008 汇总

## 9. 签署段（由 Tech Lead 填写，Implementer 不得代签）

- 签署人：____________________
- 日期：____________________
- 批准范围：____________________
- UNSUPPORTED 清单与接受理由：____________________
