# 交接数据与证据索引（2026-12-30）

> 本目录是 `AGENT_HANDOFF.md` 的随附数据快照，随仓库版本化。完整真机证据（截图 / AX dump / 日志 / 探针脚本）保留在本机 `/Users/xuesh/www/Maestro/evidence/`，由 `.gitignore` 的 `/evidence/` 忽略，**不入 git**。
> 绑定基线：main HEAD `97dfcb062e9681369c294b361685c6a466838706`（= `origin/main`，工作区干净）。

## 1. `phase1/` 交付物快照（11 份）

来源：`/Users/xuesh/WorkBuddy/2026-12-29-20-02-37/output/phase1/`（与上一会话产出同源，内容一致）。

| 文件 | 对应卡片 / 用途 | 绑定 HEAD |
|---|---|---|
| `DP-01-design.md` | `DP-01` 统一工作空间与导航替换技术方案（已冻结） | `fe57c26b` |
| `DP-02-design.md` | `DP-02` 组织架构与 AI 员工体系技术方案（已冻结） | `fe57c26b` |
| `PCR-RULING-2026-12-29.md` | 主 agent PCR 裁决台账（DP-01/DP-02 PCR + PCR-2A） | —（与仓库根同名文件一致） |
| `I0-T01-client-verification.md` | `I0-T01` 真实客户端启动回归演示 | `fe57c26b` |
| `I0-T02-acp-gap-retest.md` | `I0-T02` ACP 缺口补测（UNSUPPORTED×3 / BLOCKED×1） | `fe57c26b` |
| `I0-T03-cli-six-state-mapping.md` | `I0-T03` CLI 四列 ↔ 总纲六态映射表 | `fe57c26b` |
| `I0-T05-env-win-prototype.md` | `I0-T05` 环境 pin / Windows / 原型补测 | `fe57c26b`（清单修复另见 `a9b1f717`） |
| `I1-T01-four-way-mapping-frozen.md` | `I1-T01` 四方映射与路由上下文冻结（H-1 交出物） | `fe57c26b` |
| `I1-T02-client-verification.md` | `I1-T02` 全局布局与多面板真机验证 | `0c385717` |
| `I2-T01-client-verification.md` | `I2-T01` 首轮真机（旧 HEAD，发现 `org` 仅占位 FAIL） | `81f5679b` |
| `I2-T01-client-verification-r2.md` | `I2-T01` 新 HEAD 真机重验（角色发布 / VERSION_CONFLICT PASS，资格负向 ④a/④b BLOCKED） | `97dfcb06` |

## 2. `gates/` 关键 `gate.json` 快照（5 份）

| 文件 | 对应轮次 | `pr_head_sha` | 二进制指纹（`fingerprint` 前 8…后 6） | 覆盖 |
|---|---|---|---|---|
| `I0-T01-gate.json` | `I0-T01` | `fe57c26b…` | `a5d6623a…c68bc` | `CLIENT-SMOKE-01` / `real_client_operation=PASS` |
| `I1-T02-gate.json` | `I1-T02` | `0c385717…` | `37838ba3…3f02c` | `CLIENT-SMOKE-01`（默认 HOME 模式） |
| `I2-T01-r1-gate.json` | `I2-T01` 首轮 | `81f5679b…` | `0097b18f…1e87` | `CLIENT-SMOKE-01`；该轮 `org` 仅占位 FAIL，已由后续 HEAD 修复 |
| `I2-T01-r2-gate.json` | `I2-T01` 重验 | `97dfcb06…` | `f6e33ed7…d64d215` | `CLIENT-SMOKE-01`（默认 HOME 模式） |
| `I2-T01-r2-builtin-gate.json` | `I2-T01` 重验（隔离 HOME） | `97dfcb06…` | 同 `f6e33ed7…d64d215` | 同二进制、`serving built-in UI`，与默认 HOME 证据互补 |

> 每份 `gate.json` 均为 `method=real_client_operation`、`verdict=PASS`、`scenarios=["CLIENT-SMOKE-01"]`；仅证明冻结场景，不替代各卡 `probe/` 中补充 GUI 证据，也不代表资格子集/空资格等负向路径通过。

## 3. 本机完整证据清单（未入 git）

根目录：`/Users/xuesh/www/Maestro/evidence/`

| 目录 | 大小（约） | 关键内容 | 状态说明 |
|---|---|---|---|
| `I0-T01/` | 6.5 MB | `gate.json`、`harness-report.json`、`screenshots/diagnostics.png`、日志 | `CLIENT-SMOKE-01` 真机 PASS |
| `I0-T02/` | 32 MB | `probe/`：AX dump、截图、命令日志、`probe{3,5,6}-log.json` | **无 `gate.json`**（探针证据；四项零 Client PASS） |
| `I1-T02/` | 155 MB | `gate.json`、`harness-report.json`、`screenshots/`、`logs/`、`probe/`（8 页/布局/持久化/重载否定性探针） | 冻结场景 PASS；同页刷新 BLOCKED、旧路由/右侧宽度 NOT_TESTED |
| `I2-T01/` | 55 MB | `gate.json`、`harness-report.json`、`probe/`（首轮 `org` 仅占位） | 旧 HEAD 证据，**不得顶替新 HEAD** |
| `I2-T01-r2/` | 163 MB | `gate.json`、`harness-report.json`、`probe/`（角色发布/草稿恢复/VERSION_CONFLICT/`harness-builtin`/`head-provenance.txt`） | 新 HEAD 证据；④a/④b 资格负向 BLOCKED |

补充说明：
- 证据目录内 `probe/` 下的 Swift 工具（如 `keyctl`、`axmouse`、`axgeom2`）与脚本为当轮探针编译/生成物，仅用于真实 GUI 驱动与读屏，不调用业务 IPC/API。
- 默认 HOME 下客户端 `stderr` 为 `[maestro-update] serving rt-e2e-2 1.4.5`（旧运行包覆盖内置 UI）；隔离 HOME 下为 `[maestro-update] serving built-in UI`。报告与探针已分别记录两种模式。
- 用户真实 HOME 与 `maestro.db` 未被修改；隔离临时 HOME 已在当轮结束清理。
