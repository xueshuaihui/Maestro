# TASK-I1.1-012 — Windows 真机复跑（I1.1 出口门）

> 本文件承接原仓库根 `todo.md` 的 WINDOWS-012-001（2026-12-15 并入迭代目录，根目录不再单开待办文件）。
> 只记录"当前执行环境做不了、必须换机器或由人执行"的事项；流程内本可自动完成的活不进这里。

**状态**：待处理（2026-12-14 建，2026-12-15 迁移）

**为什么在这做不了**：012 的真实客户端门要 `msiexec` 静默安装 + 启动桌面客户端 + 卸载，只能在 Windows 上跑；当前执行机是 macOS。代码已合并（PR #100 → `4c99e465`），但客户端证据停留在旧 head `73dea71`（代码 `53b48a8`），按 TC-106 已在合并后失效，所以 012 的完成登记只记"代码已合"，Windows 场景按 I1.1 出口门一次性复跑。

**允许的结论**：跑通 → 本迭代 Windows 出口记为 PASS；跑不通 → 记 `DEF-I1.1-012-*` 并开修复分支，不得把本条目直接关掉。

## 前置

- Windows 11 x64，管理员可用的干净用户（或新建本地用户，确保 `%LOCALAPPDATA%` 为空）。
- 工具链按 CI 钉住的版本：Node `v26.15.0`、pnpm `12.29.0`、cargo/rustc/clippy `1.100.1`、Python `3.12.10`（仓库 CI pin 是 `1.98.1`，`scripts/check_toolchain.py` 会校验）。
- 仓库 clone 到 `4c99e465`（或更新的 main），分支工作区干净。

## 步骤

1. `git checkout -b verify/TASK-I1.1-012-windows <main sha>`，只在该分支上写证据。
2. 打安装包：`pwsh -File deploy/windows/build-installer.ps1`，记下输出的 `maestro-desktop-client_<ver>_x64_en-US.msi` 路径与 SHA256（MSI 不入库）。
3. 场景 1（`CLIENT-TASK-I1.1-012-01`，AC-01）：`smoke-install.ps1` 静默安装 → 启动主窗口（1280×800，标题 "Maestro Desktop Client"）→ 进 Dev/Diagnostics 确认 daemon `alive` → 正常退出 → `smoke-uninstall.ps1` 卸载 → 确认卸载项消失。截图/录屏 + 脱敏日志 + 安装包 SHA256 一并留下。
4. 场景 2（`CLIENT-TASK-I1.1-012-02`，AC-02）：全新用户首启 → 核对 `%LOCALAPPDATA%\local.maestro.desktop\` 下 `runtime\`、`maestro.db`、`backups\`、`migrations\`、`diagnostics\` 齐全 → 触发 `db.backup` 落进 `backups\` → 确认 Roaming/ProgramData 无数据 → 日志带 `log_schema=maestro.log/1.6.0` 且无 token/secret。
5. 回填：`tests/evidence/TASK-I1.1-012/result.json` 的 `tested_commit_sha` 写实际验证的 head（本次为 `4c99e465`）、更新 MSI `path`/`sha256`；截图与日志放 `tests/evidence/TASK-I1.1-012/verifier/round-<UTC 时间戳>/`；旧的 `gate-results2-012.json` 保留不动（历史证据）。
6. 提 PR（只动 `tests/evidence/TASK-I1.1-012/` + 本文件的状态行，**不得改 `docs/tasks/tasks.yaml`**），在 PR 里贴两条场景的结论与被测 head。

## 判定

- 两条场景都 PASS → PR 合并，把本文件状态改为"已完成（head + 日期）"，并把结论补进 `docs/iterations/I1.1-session.md` 的出口记录。
- 任一失败 → 记 `DEF` 到 `docs/iterations/i1.1/TASK-I1.1-012/`，按分支纪律开修复分支，本条目保持"待处理"。

## 参考

- 场景原文：`tests/evidence/TASK-I1.1-012/README.md`（含"新 Head SHA 使证据失效"的规矩）。
- 合并上下文与豁免理由：PR #100 的评论（2026-12-14）。
- 本轮失败/成功的判定口径：`docs/44_每迭代真实客户端验证与开发修复全验证闭环规范.md`。
