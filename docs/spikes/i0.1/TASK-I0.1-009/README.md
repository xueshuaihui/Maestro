# TASK-I0.1-009 — 跨平台 Spike Client Harness（Windows 可用）

本目录是 001 Harness 的**独立副本**（基线 `e48b655d0e1896ac1a230d44e3c332c6b0d24a1d`），
bundle id `com.maestro.spike.i0.1-009`。绝不修改 `spikes/i0.1/TASK-I0.1-001/`；
本任务不写仓库根 `src/` / `src-tauri/`。

## 内容与边界

| 能力 | 状态 |
|---|---|
| Tauri v2 桌面窗口、托盘三项、关窗隐藏、活动任务三按钮退出 | 复制自 001，保留 |
| Scenario Manifest 加载、实际结果/错误/脱敏日志、证据导出 | 复制自 001，保留 |
| Daemon 心跳、父进程看门狗、pid+启动时间身份校验后终止 | `platform.rs`：Unix 原语义 / Win32 实现 |
| app-data、原子替换、文件 reveal | `platform.rs`：`~/Library/Application Support` / `%APPDATA%`，`rename` / `MoveFileExW`，`open` / `explorer.exe /select,` |
| Windows argv 进程身份 | `UNSUPPORTED`（无 WMI，仅 exe 路径 + 启动时间） |
| NSIS per-user 安装/卸载 | `tauri.windows.conf.json`、`install.ps1`、`uninstall.ps1`；未签名，SmartScreen 需人工放行 |
| macOS 端到端回归 | `UNSUPPORTED`，由机 A Orchestrator 在本 PR Head SHA 上派发独立 verifier；禁止机 B 推断 |
| 真实客户端 Gate PASS | 本实现不声称；由独立 Client Operation Verifier 出具 |
| 截屏/录屏自动采集 | 不实现；verifier 通过原生文件选择器提供（证据导出仅复制现有文件） |

## 复现

```bash
export PATH="$HOME/.cargo/bin:$PATH"
export RUSTUP_DIST_SERVER=https://rsproxy.cn RUSTUP_UPDATE_ROOT=https://rsproxy.cn/rustup
cd docs
pnpm --dir spikes/i0.1/TASK-I0.1-009 install --registry=https://registry.npmmirror.com
pnpm --dir spikes/i0.1/TASK-I0.1-009 test
pnpm --dir spikes/i0.1/TASK-I0.1-009 typecheck
cargo +stable-x86_64-pc-windows-msvc test --manifest-path spikes/i0.1/TASK-I0.1-009/client-harness/src-tauri/Cargo.toml --target x86_64-pc-windows-msvc
cargo +stable-x86_64-pc-windows-msvc clippy --manifest-path spikes/i0.1/TASK-I0.1-009/client-harness/src-tauri/Cargo.toml --target x86_64-pc-windows-msvc --all-targets -- -D warnings
export RUSTUP_TOOLCHAIN=stable-x86_64-pc-windows-msvc
pnpm --dir spikes/i0.1/TASK-I0.1-009 build:win
```

Windows 原生 Rust 工具链是必需前置：MSVC Build Tools + Windows SDK 已安装，
`stable-x86_64-pc-windows-msvc` 已加入；默认 GNU host toolchain 在编译
`parking_lot_core` 时会找不到 `dlltool.exe`，因此命令显式带 `+stable-x86_64-pc-windows-msvc`。

## 关键文件

- `client-harness/src-tauri/src/platform.rs` — 平台抽象 + 真实自检
- `client-harness/src-tauri/src/porting.rs` — git provenance / macOS 回归状态
- `client-harness/src/pages/PlatformPage.tsx` — “Porting & Regression” 与 “Client Gate binding” 卡片
- `client-scenario.yaml` — 4 条冻结场景（AC-01..04 一一对应）
- `adr/ADR-009-cross-platform-harness.md` — Draft，Tech Lead 签署，008 汇总
- `evidence/SUMMARY.md` — 实际运行过的命令、退出码与待验证项

风险：双 Harness 复制漂移（001 后续修复需单独 CR 镜像到 009）；平台差异与未测能力
全部按 `NOT_TESTED` / `UNSUPPORTED` 记录，不写成 PASS。
