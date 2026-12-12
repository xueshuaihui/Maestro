# Maestro Desktop — Quick Start (Windows 开发安装包)

> 面向"用 msi 装好、首次启动、确认数据/日志落盘位置"的最小上手文档，对应
> TASK-I1.1-012 AC-01（干净环境安装/启动/卸载）与 AC-02（数据与日志存储符合 OS 约定）。
> 打包/发布的完整流程与版本固定见 [16_构建发布与运行维护.md](16_构建发布与运行维护.md)；
> 构建命令与工具链前置见 [BUILD.md](../BUILD.md)。

## 0. 前置条件

安装版运行需要 **WebView2 Runtime**（Windows 11 自带；旧系统由安装引导或
`%LOCALAPPDATA%\tauri` 中的 bootstrapper 提供）。安装包本身由
[`deploy/windows/build-installer.ps1`](../deploy/windows/build-installer.ps1) 从指定 git HEAD
可复现产出，构建机需 Node/pnpm/Rust/MSVC Build Tools（详见 deploy/windows 目录的 README）。

## 1. 获取安装包

在仓库根构建当前 HEAD 的 msi：

```powershell
powershell -ExecutionPolicy Bypass -File deploy/windows/build-installer.ps1
```

脚本打印所产出 `.msi` 的**绝对路径与 SHA256**，并把副本与 `.sha256` sidecar 放到
`deploy/windows/dist/`。构建产物原始位置为
`src-tauri/desktop/target/release/bundle/msi/Maestro Desktop Client_0.1.0_x64_en-US.msi`
（`target/` 被 git 忽略，不入库；安装包身份以记录的 SHA256 为准）。

> 注意：`tauri build` 会用 bundle 信息 patch exe，"安装后的 exe 哈希" ≠ "构建产物 exe 哈希"；
> 追踪安装包时以 **MSI 的 SHA256** 为准，构建身份以 **release exe 内嵌的 commit（= HEAD）** 为准。

## 2. 安装

图形安装：双击 msi，跟随向导即可（目标版本 0.1.0，产品名 "Maestro Desktop Client"）。

静默安装（无需提权，写入当前用户）：

```powershell
msiexec /i "…\Maestro Desktop Client_0.1.0_x64_en-US.msi" /qn ALLUSERS=2 MSIINSTALLPERUSER=1 /L*V install.log
```

`ALLUSERS=2 MSIINSTALLPERUSER=1` 表示 **per-user** 安装、**不需要管理员权限**，与下面的
per-user 数据目录约定一致。

## 3. 首次启动

从开始菜单/桌面启动 **Maestro Desktop Client**，主窗口为 1280×800、标题 "Maestro Desktop Client"。
首启会触发一次数据库迁移（`db.migrate`），在用户数据目录创建 `maestro.db`。

同一个可执行文件即守护进程：客户端以子进程方式拉起 `--daemon`（无独立服务、无开机自启），
因此正常退出即回收 daemon。

## 4. 数据目录位置（AC-02）

全部用户态数据落在 Windows **per-user LocalAppData Known Folder**，不写系统全局目录、不需管理员：

```
%LOCALAPPDATA%\local.maestro.desktop\
├── runtime\        # daemon 发布文件（端口/PID/token 等发布记录）
├── maestro.db      # SQLite 主库（首启 migration 创建）
├── backups\        # db.backup 产生的备份
├── migrations\     # 首次使用时落盘的内嵌迁移 SQL
└── diagnostics\    # 诊断/故障注入库（failure-injection.db 等）
```

该布局由运行时代码固定（标识符 `local.maestro.desktop` 来自 `src-tauri/desktop/tauri.conf.json`；
`runtime_dir = app_local_data_dir/runtime` 见 `src-tauri/desktop/src/lib.rs`，
`db_root` 含 `maestro.db/backups/migrations/diagnostics` 见 `src-tauri/desktop/src/db.rs`）。
可用文件资源管理器进入 `%LOCALAPPDATA%\local.maestro.desktop\` 核对。

> 干净首启验证：新建一个 Windows 本地用户 profile，在该 profile 首次安装/启动后再看上述目录，
> 才是 AC-02 的权威证据（安装脚本在旧 profile 复用旧数据，不代表"首启"）。

## 5. 日志与脱敏（如实说明现状）

**当前没有独立的 per-user 日志目录。** daemon 进程的 stdout/stderr 被**继承**（见
`src-tauri/desktop/src/client.rs` 的 `Stdio::inherit()`），未单独落盘到数据目录。因此：

- 交互启动时，日志随客户端进程输出（控制台/父进程捕获）。
- 结构化日志遵循 `log_schema=maestro.log/1.6.0`，每行携带 correlation 字段，且**不得**出现
  token / 密钥 / 私有推理明文（脱敏由运行时的 `correlation_fields` 等保证）。
- 诊断页支持导出/展示运行日志；证据归档时只保留**脱敏**副本。

若后续验收要求"落盘日志目录"，需改动桌面 crate（`src-tauri/`），**超出 TASK-I1.1-012 写范围**，
应作为独立变更（D2）走评审，不在本文档虚构路径。

## 6. Dev / Diagnostics 页入口

主窗口导航到 **Dev / Diagnostics** 页（`src/src/features/diagnostics/DiagnosticsPage.tsx`）。
在该页触发 `system.getStatus`、`db.getStatus`、daemon 状态刷新，以及 016 的 DB 区块、
006 的 Event/Outbox 区块，确认安装版（非 dev 构建）真实 daemon 已 attach、DB 为 migrated/ok。
`db.backup` 触发的文件应写入 `%LOCALAPPDATA%\local.maestro.desktop\backups\`。

## 7. 静默卸载

```powershell
# 通过 ProductCode（{GUID}，见注册表 Uninstall 项）静默卸载
msiexec /x "{ProductCode}" /qn
```

或用现成驱动脚本：

```powershell
powershell -ExecutionPolicy Bypass -File deploy/windows/smoke-uninstall.ps1 -MsiPath "…\….msi"
```

卸载会移除程序文件与"应用/程序"卸载条目；**用户数据目录 `%LOCALAPPDATA%\local.maestro.desktop` 按保留策略保留**
（清理该目录由 TASK-I1.1-003 负责，非本任务缺陷；证据回收可用 `smoke-uninstall.ps1 -RemoveData`）。

## 8. 故障排查

| 现象 | 处理 |
|---|---|
| 安装报 WebView2 缺失 | 安装 Evergreen WebView2 Runtime 后重试；确认 bootstrapper 未被杀软拦截。 |
| 需要管理员 / UAC 弹窗 | 应使用 `ALLUSERS=2 MSIINSTALLPERUSER=1` 走 per-user；若仍提权，检查是否指定了 per-machine 目标。 |
| 首启无 `maestro.db` | 说明迁移未完成；按 TC-035 lane 记录 migration 错误与脱敏日志，回交 Implementer，勿手建半态库。 |
| Diagnostics 显示 STOPPED / stale publication | 按 015 语义**不得**自动重发 spawn；截图 + 记录后判 FAIL。 |
| 数据出现在 Roaming/ProgramData | 违反 AC-02，属 Finding（G-SEC 联动），阻断合并。 |
| 卸载后卸载条目仍在 | 残留策略 Finding，回交修复。 |

任何失败都请保留**脱敏**后的 `install.log` / 运行日志片段（去除 token/路径隐私）随证据归档。

## 9. 平台范围与证据

- 主支持系统：**Windows 11 x64**。macOS / Linux 打包在本迭代 **NOT_TESTED**（无对应主机），
  不得以 Windows 结果替代声称通过。
- 真实客户端 GUI 验证（`CLIENT-TASK-I1.1-012-01` / `-02`）由独立 Client Operation Verifier 执行，
  证据目录说明见 [迭代证据 README](iterations/i1.1/TASK-I1.1-012/README.md)。
