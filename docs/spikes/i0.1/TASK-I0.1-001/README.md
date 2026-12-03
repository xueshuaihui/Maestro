# TASK-I0.1-001 — Tauri v2 桌面壳与首发 OS 行为验证（Spike）

本目录是 **I0.1 技术验证**的隔离 Spike，不是生产代码。正式 Monorepo、`src/`、`src-tauri/` 由 I1.1 的 `TASK-I1.1-001` 建立；本目录中的任何实现都不得直接复制进生产目录，必须先经 ADR 与任务验收。

## 要验证什么

| 行为 | 验证方式（本 Spike 的实现） |
|---|---|
| 主窗口启动 | Tauri v2 创建 `main` 窗口，记录真实 `inner_size()` / `scale_factor()` |
| 窗口显示/隐藏 | `show()` / `hide()` 后读取 `is_visible()` |
| 系统托盘 | `TrayIconBuilder` 创建托盘图标与 `show` / `quit` 菜单 |
| 自动启动 Daemon | 拉起 `app/daemon-child.mjs` 子进程，等待心跳文件写出 |
| Daemon 崩溃重启 | kill 子进程后重新拉起，校验新 pid 与心跳恢复 |
| 活动任务关闭保护 | `active_tasks > 0` 时 `CloseRequested` 被 `prevent_close()` 拦截并发出通知 |
| 通知 | `permission_state` / `request_permission` / `send`，并注册 `on_action` 回调 |
| 显式退出 | 退出前停止 Daemon，进程退出码 0 |

每一项都由程序自身读取状态后写入 `evidence/`，不存在"看图判定"的证据。

## 目录

```text
TASK-I0.1-001/
├── app/                     # 前端静态页 + daemon stand-in（Node 子进程）
├── src-tauri/               # Tauri v2 桌面壳（Spike 专用，非生产结构）
│   └── src/{main.rs,daemon.rs,behavior.rs}
├── harness/                 # 可单测的纯 TS 规则：关闭策略、Daemon 状态机、通知降级
├── tests/                   # vitest：规则单测 + 子进程集成 + 真实二进制自检
├── scripts/                 # selfcheck.mjs（跑二进制）、build-evidence.mjs（生成证据）
└── evidence/                # 产物：summary.md / environment.json / result.json / 运行日志
```

## 前置条件

- Windows 11（首发 OS），已安装 WebView2 运行时（Windows 11 自带）。
- Rust 1.8x+（本机实测 1.100.1，目标 `x86_64-pc-windows-gnu`）。若 `rustc` 不在 PATH，先加入 `~/.cargo/bin`。
- **GNU 目标必须能在 PATH 上找到 `dlltool.exe` 与 `gcc`**：本机由 MSYS2 MinGW-w64 提供（`C:\msys64\mingw64\bin`）。缺少时构建会以 `error calling dlltool 'dlltool.exe': program not found` 失败——这是实测踩到的坑，不是偶发。
- Node.js 20+ 与 pnpm 10+（本机实测 Node 22.23.4 / pnpm 12.26.0）。

> 已知环境注意：
> - `pnpm install` 在 pnpm 12 下可能以 `ERR_PNPM_IGNORED_BUILDS`（esbuild）结束，但依赖已就绪、工具可正常执行。需要消除该提示时执行 `pnpm approve-builds`。
> - 构建命令建议显式带上工具链路径，例如 Git Bash：
>   `export PATH="$HOME/.cargo/bin:/c/msys64/mingw64/bin:$PATH"`。

## 复现步骤

```bash
pnpm install
pnpm typecheck        # tsc --noEmit
pnpm lint             # eslint
pnpm test             # vitest（含子进程集成；未构建时自检用例自动跳过并在输出中体现）
pnpm build:app        # cargo build（debug 二进制）

# 真实 GUI 自检（写 evidence/selfcheck-run.json）
WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS="--no-sandbox --single-process --disable-gpu" \
  ./src-tauri/target/debug/maestro-spike-desktop.exe --self-check --active-tasks 0 \
  --out evidence/selfcheck-run.json

# 无 GUI 的 Daemon 生命周期复核（写 evidence/daemon-check.json）
./src-tauri/target/debug/maestro-spike-desktop.exe --headless-daemon --out evidence/daemon-check.json
```

`pnpm test` 与真实自检的区别：前者验证规则与子进程契约，后者是真实桌面壳的行为实测。**未构建二进制时 `pnpm test` 会跳过自检用例，不得把跳过读作通过**。

### 关于 `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS`

在 Agent 沙箱/无交互桌面的启动上下文里，WebView2 建窗会**永久挂起**（窗口句柄已创建、CPU 占用接近 0、`setup` 从不执行、`RunEvent::Ready` 从不到达）。排查结论：Chromium 多进程沙箱的子进程创建无法完成，主线程等待建窗回调死锁。去掉窗口定义（`windows: []`）后事件循环完全正常，可证明卡点在 WebView2 而非事件循环本身；`--disable-gpu` 与 `visible:true` 都无效，`--no-sandbox --single-process` 才恢复。

**这是绕过执行沙箱的手段，不是产品建议。** 正常桌面环境是否有同样问题、不加参数是否正常，本 Spike 未验证。详细过程见 `evidence/summary.md` 第 4 节。

### 其他开关

| 参数 | 用途 |
|---|---|
| `--self-check` | 执行脚本化行为自检，输出 JSON 并据结果设置退出码（PASS=0，其余=2） |
| `--headless-daemon` | 只跑 Daemon 生命周期检查，不创建任何窗口（用于无 GUI 环境交叉验证） |
| `--hold-ms <n>` | 自检结束后让窗口保持可见 n 毫秒，便于人工观察或外部工具质询窗口对象 |

## 实测结论（2026-12-03，Windows 11 26200）

10 个用例：**8 PASS / 2 NOT_TESTED / 0 FAIL / 0 BLOCKED**。窗口、显示隐藏、托盘、Daemon 启停与崩溃重启、活动任务关闭保护、通知发送链路均实测通过；**通知点击回调**与**权限拒绝降级**因需要人工交互记为 `NOT_TESTED`，任务卡验收对应两项尚未闭合。详见 `evidence/summary.md`。

## 证据契约（DOC-040）

`evidence/result.json` 至少包含 `task_id`、`status`、`tested_at_utc`、`environment_ref`、`test_cases`、`evidence_refs`、`limitations`。`status` 只取 `PASS` / `FAIL` / `UNSUPPORTED` / `NOT_TESTED` / `BLOCKED`。

- `PASS`：本机实测通过，有可复核观察值。
- `UNSUPPORTED`：该 OS/平台无此能力或 API。
- `NOT_TESTED`：需要人工操作或另一环境，本次未执行；**不等于通过**。
- `BLOCKED`：缺少前置条件（如工具链、权限）无法执行。

`environment.json` 不含任何凭证、Token、Cookie 或完整环境变量。

## 范围外

- 不验证安装包（NSIS/MSI）产出与升级；不验证 MSVC 目标；不验证 macOS/Linux。
- 不实现真实 Maestro Daemon、IPC、Session、ACP；这些属于 I0.1-002/003/004/005/006。
- 不做多显示器、DPI 缩放矩阵、深色模式等 UI 细节验收。
