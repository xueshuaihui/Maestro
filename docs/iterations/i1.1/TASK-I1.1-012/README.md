# TASK-I1.1-012 — 迭代记录目录

任务：**安装包 Smoke Test 与首启数据目录**（Release / Desktop，权威定义见
`docs/tasks/tasks.yaml` 的 `TASK-I1.1-012` 块）。验收：AC-01 干净环境安装/启动/卸载检查通过；
AC-02 数据与日志存储符合 OS 约定。

> 卡头缺陷说明：`docs/tasks/cards/TASK-I1.1-012.md` 的标题/领域/测试行存在已记录的复制粘贴误植
> （显示为另一任务的"统一日志/Correlation"且测试写 TC-038）；**以 tasks.yaml 为权威**，本迭代按
> tasks.yaml 的 AC-01/AC-02 与 client_validation 场景实现。

## 本目录内容

| 路径 | 内容 | 归属 |
|---|---|---|
| `README.md` | 本文件：目录说明与索引 | Implementer |
| （验证轮次目录） | 独立 Client Operation Verifier 写入的真实客户端证据轮次 | Client Operation Verifier |

证据契约位于
[`tests/evidence/TASK-I1.1-012/`](../../../../tests/evidence/TASK-I1.1-012/README.md)
（tests 为 012 写范围，故证据契约随实现入库）。

## 交付物索引（均在 012 写范围内）

- 构建脚本与 bundle 覆盖：`deploy/windows/`（见其 README）
- 安装/卸载 smoke 驱动：`deploy/windows/smoke-install.ps1`、`deploy/windows/smoke-uninstall.ps1`
- 离线守卫测试：`tests/test_installer_smoke.py`（绑定 TC-035 / TC-043 / TC-105 / TC-106 / TC-109）
- 用户文档：[`docs/quick-start.md`](../../../quick-start.md)

## 真实客户端场景（须由独立 Verifier 执行，不得以自测替代）

- `CLIENT-TASK-I1.1-012-01`（AC-01）：干净环境静默安装 → 启动主窗口 → Dev/Diagnostics 回显 alive daemon →
  正常退出 → 卸载且卸载器条目消失。
- `CLIENT-TASK-I1.1-012-02`（AC-02）：新 profile 首启 → 校验 `%LOCALAPPDATA%\local.maestro.desktop\`
  布局（`runtime\`、`maestro.db`、`backups\`、`migrations\`、`diagnostics\`）→ 触发 `db.backup` 落
  `backups\` → 确认 Roaming/ProgramData 无数据 → 脱敏日志携带 `log_schema=maestro.log/1.6.0`。

冻结的场景步骤（前置条件、UI 步骤、预期结果、失败/恢复、清理）以 Task Execution Plan 的
`client_validation.scenarios` 为准；Verifier 证据写入本目录的轮次子目录，`tested_commit_sha` 必须等于
PR Head SHA。修复产生新 Head SHA 后，本任务完整必需验证矩阵在新 SHA 全量重跑（TC-106）。

## 平台范围

Windows 11 x64 为主支持系统并已实测；macOS/Linux 打包 **NOT_TESTED**（无对应主机），不得冒充 PASS。
