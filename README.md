# Maestro

**AI Software Organization** —— 面向软件交付的 AI 组织与协作执行平台。Local-first 桌面应用（Tauri Desktop + 独立 Rust Daemon + SQLite），组织 AI 员工、按工作流协调本机外部 CLI（ACP）完成软件生产与交付。

> **当前状态（2026-12-29 起）：第一阶段 I0–I8 执行中。** 2026-12-28 飞书对齐稿拍板通过后已解除「当前版本暂停」；新产品设计、I0–I12 迭代规划、现状盘点、领域模型与架构、历史档案已全部同步至飞书线上知识库，本地 `docs/` 已下线。现行项目指令与项目级规则维护在 [.rules/README.md](.rules/README.md)，按依赖顺序领取、技术方案包门禁与执行纪律见 [.rules/engineering.md](.rules/engineering.md)，新版交互原型保留在 [prototype/web](prototype/README.md)。

## 线上知识库与快速导航

线上文档根节点：<https://my.feishu.cn/wiki/H7CPwyUTLiVER2k7fgQcZwTinfe>（固定 6 篇子页面，全部经 `lark-cli` 维护）

| 想了解 | 去哪 |
|---|---|
| 文档集总览、读法与线上维护规则 | [Maestro 工程文档（README）](https://my.feishu.cn/wiki/Q636wjpD0i4DtOkGxPPctjYonYX) |
| 现在能跑什么、还欠什么验证 | [00 现状盘点](https://my.feishu.cn/wiki/XhqlwAl44iC0u0kR9Urcz6s9nEf) |
| 目标产品与总体设计 | [01 产品总纲](https://my.feishu.cn/wiki/OsCnwnOE5ivlGtkmEdocpZWqnVe) |
| 迭代路线 I0–I12、新旧编号映射、执行规范 | [02 迭代规划与映射](https://my.feishu.cn/wiki/MteCw5oPAiPxE7kkwiXcTEWrn2d) |
| 领域模型 / 状态机 / 架构 / 契约 / ADR | [03 领域模型与架构](https://my.feishu.cn/wiki/LG47w0Dkfi3uAJkDooScVp8znme) |
| 历史演进、决策、教训、删除记录与取回凭据 | [04 历史压缩总结](https://my.feishu.cn/wiki/D2alwPPDqiBG7akhwvoc00EenRb) |
| 项目级规则（飞书 CLI、线上文档、原型、工程纪律） | [.rules/README.md](.rules/README.md) |
| Agent 任务领取与派发入口提示词（主/subagent 分工与看板机制） | [AGENT_TASK_CLAIM.md](AGENT_TASK_CLAIM.md) |
| 当前交接提示词与阶段数据快照 | [AGENT_HANDOFF.md](AGENT_HANDOFF.md)｜[handoff/DATA-INDEX.md](handoff/DATA-INDEX.md) |
| 第一阶段 PCR 裁决与执行授权台账 | [PCR-RULING-2026-12-29.md](PCR-RULING-2026-12-29.md) |
| 构建与运行 | [BUILD.md](BUILD.md) |
| 版本发布史 | [CHANGELOG.md](CHANGELOG.md) |

## 仓库结构

```
src-tauri/        Rust workspace（7 crate + desktop 壳；Daemon 为权威）
src/              前端（React 19 + TypeScript + antd 6 + Vite）
contracts/        IPC 契约四件套（commands / events / ipc.schema / schema.sql）
migrations/       SQLite 迁移链 0001–0008（已应用即冻结）
data/             内置工作流资产（4 工作流 / 15 门 / 76 检查）
prototype/web/    交互事实基准（新版原型，纯前端 mock，仅本地维护、不移植）
.rules/           项目级规则（线上文档维护、飞书 CLI、工程纪律、原型边界）
tests/            守卫与测试资产
scripts/          活工具链（构建/契约同步/真机驱动 client_harness + keyctl 等）
deploy/           安装与发布脚本（per-user，无 UAC）
ops/ledger/       CI 镜像计划与依赖锁摘要（活资产）
```

## 开发约定（摘要）

- **事实来源分工**：产品设计与现状数字只看线上知识库（现状数字只写线上 `00`）；操作口径看 `.rules/`；实现以代码与契约为准；原型以本地 `prototype/web` 为交互基准，代码不移植。
- **线上文档维护**：全部经 `lark-cli` 写入飞书知识库，命令、空间与节点 token 映射见 [.rules/feishu-cli.md](.rules/feishu-cli.md)；三态纪律与更新流程见 [.rules/online-docs.md](.rules/online-docs.md)。
- **规则集守卫**：改 `.rules/` 后 `python3 scripts/rules_lifecycle.py --sync`，验证 `--verify`。
- **契约先行与三态纪律**：commands / events / ipc.schema 三处同步、版本四载体一致、mutating 命令强制幂等键；`[已实现] / [仅设计] / [待定]` 标注见 [.rules/engineering.md](.rules/engineering.md)。
- **执行器口径**：应用不带执行引擎；本机 0 个健康 CLI 时硬阻断、无兜底。
- **执行授权与分支**：2026-12-29 起已授权实际代码改动、提交并及时推送远程；实现按 `feature/<TASK-ID>/<claim-id>` 分支切片推进，范围限定于 [PCR-RULING-2026-12-29.md](PCR-RULING-2026-12-29.md) 获批项；I0 出口口径变更已同意（Windows per-user 与原型 104 条断言移交 `I8-T04`/`DP-08`，不删项、不标 PASS）。

## 历史物料

2026-12-26 与 2026-12-28 两轮治理重置已把旧文档集、旧原型、历史证据包与旧流程工具整体下线；2026-12-28 起新版文档上云、本地 `docs/` 删除。取回凭据：tag `docs-reset-pre`（`8ee3d05`）与 `baseline-reset-pre`（`a35870d`）；根证据归档包与承接去向见线上 `04 历史压缩总结` §6/§7 与 [.rules/README.md](.rules/README.md)。
