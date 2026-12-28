# Maestro

**AI Software Organization** —— 面向软件交付的 AI 组织与协作执行平台。Local-first 桌面应用（Tauri Desktop + 独立 Rust Daemon + SQLite），组织 AI 员工、按工作流协调本机外部 CLI（ACP）完成软件生产与交付。

> **当前基线（2026-12-28）**：产品方向与迭代路线以 [docs/01_产品总纲.md](docs/01_产品总纲.md) 与 [docs/02_迭代规划与映射.md](docs/02_迭代规划与映射.md)（I0–I12）为准；交互事实基准为 [prototype/web](prototype/README.md)；**现状三态一律以 [docs/00_现状盘点.md](docs/00_现状盘点.md) 实测为准**。

## 快速导航

| 想了解 | 去哪 |
|---|---|
| 现在能跑什么、还欠什么验证 | [docs/00_现状盘点.md](docs/00_现状盘点.md) |
| 目标产品与总体设计 | [docs/01_产品总纲.md](docs/01_产品总纲.md) |
| 迭代路线 I0–I12、新旧编号映射、执行规范 | [docs/02_迭代规划与映射.md](docs/02_迭代规划与映射.md) |
| 领域模型 / 状态机 / 架构 / 契约 / ADR | [docs/03_领域模型与架构.md](docs/03_领域模型与架构.md) |
| 历史演进、决策、教训、删除记录与取回凭据 | [docs/04_历史压缩总结.md](docs/04_历史压缩总结.md) |
| 构建与运行 | [BUILD.md](BUILD.md) |
| 版本发布史 | [CHANGELOG.md](CHANGELOG.md) |

## 仓库结构

```
src-tauri/        Rust workspace（7 crate + desktop 壳；Daemon 为权威）
src/              前端（React 19 + TypeScript + antd 6 + Vite）
contracts/        IPC 契约四件套（commands / events / ipc.schema / schema.sql）
migrations/       SQLite 迁移链 0001–0008（已应用即冻结）
data/             内置工作流资产（4 工作流 / 15 门 / 76 检查）
prototype/web/    交互事实基准（新版原型，纯前端 mock，仅参照不移植）
docs/             6 份工程文档（唯一事实来源，平铺）
tests/            守卫与测试资产
scripts/          活工具链（构建/契约同步/真机驱动 client_harness + keyctl 等）
deploy/           安装与发布脚本（per-user，无 UAC）
ops/ledger/       CI 镜像计划与依赖锁摘要（活资产）
```

## 开发约定（摘要）

- **契约先行**：commands / ipc.schema / events 三处同步，版本四载体一致；mutating 命令强制幂等键。
- **三态纪律**：[已实现] / [仅设计] / [待定]，现状数字只写 `docs/00`，实测回填。
- **切片闭环**：契约 → 实现 → 守卫 → 真机证据（`scripts/client_harness.py`）→ 合并 → 回写 `docs/00`；详见 `docs/02` §12。
- **文档守卫**：改 `docs/` 后 `python3 scripts/docs_lifecycle.py --sync`，验证 `--verify`。
- 执行器口径：应用不带执行引擎；本机 0 个健康 CLI 时硬阻断、无兜底。

## 历史物料

2026-12-26 与 2026-12-28 两轮治理重置已把旧文档集、旧原型、历史证据包与旧流程工具整体下线。取回凭据：tag `docs-reset-pre`（`8ee3d05`）与 `baseline-reset-pre`（`a35870d`）；根证据归档包与承接去向见 `docs/04` §6/§7。