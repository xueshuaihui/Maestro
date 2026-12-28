# Maestro 项目级规则（.rules/）

> **生效日期：** 2026-12-28 ｜ **当前状态：** 2026-12-28 起「当前版本暂停」。
> 新产品设计、迭代规划与历史档案已同步至飞书知识库，本地 `docs/` 下线；项目级规则集中维护在 `.rules/`，新原型源码保留在 `prototype/`。

## 事实来源分工

| 内容 | 单一事实来源 | 位置 |
|---|---|---|
| 产品设计总纲、I0–I12 迭代规划、现状盘点、领域模型与架构、历史档案 | 飞书线上知识库（6 篇固定子页面） | `https://my.feishu.cn/wiki/H7CPwyUTLiVER2k7fgQcZwTinfe` |
| 项目级规则（线上文档维护、飞书 CLI、工程纪律、原型边界） | 本目录 | `.rules/` |
| 产品代码、契约、迁移、内置工作流、构建/守卫脚本 | Git 仓库 | `src-tauri/`、`src/`、`contracts/`、`migrations/`、`data/`、`scripts/`、`tests/` |
| 交互事实基准（新版原型，可运行源码） | 本地仓库 | `prototype/web/`（不同步到知识库） |

线上文档与本地规则冲突时：以本目录为**操作口径**，以线上知识库为**产品与现状事实口径**；仓库代码与契约仍是实现的单一事实来源。

## 规则文件索引

| 文件 | 职责 |
|---|---|
| `README.md` | 本索引；暂停状态声明与事实来源分工 |
| `feishu-cli.md` | 飞书 CLI 的应用规则：身份、空间、节点 token 映射、读写命令、转义与回读校验 |
| `online-docs.md` | 线上知识库 6 篇子页面的集合、三态与更新治理口径 |
| `prototype.md` | 原型本地维护规则：为何留本地、与生产栈边界、运行方式 |
| `engineering.md` | 从总纲/迭代规划抽离的工程执行纪律与暂停期约束 |
| `FILE_INDEX.txt` / `SHA256SUMS.txt` | 规则集索引与哈希清单（自动生成，勿手改） |

## 维护规则

1. **本地不恢复 `docs/`**：所有产品文档只维护在线上知识库；本地只保留 `.rules/`、`prototype/` 与代码契约。
2. **规则变更走索引守卫**：改完 `.rules/*.md` 后运行 `python3 scripts/rules_lifecycle.py --sync` 重建 `FILE_INDEX.txt` + `SHA256SUMS.txt`，并用 `python3 scripts/rules_lifecycle.py --verify` 校验。CI 中的 `rules_lifecycle` 与 `ci_plan_sync` 守卫会拒绝规则集漂移。
3. **线上文档变更走飞书 CLI**：按 `feishu-cli.md` 操作，禁止以本地文件副本替代线上单源；节点 token 变更须同步更新 `feishu-cli.md` 的映射表并重算规则哈希。
4. **暂停期纪律**：不启动新迭代、不改动冻结契约/迁移/守卫口径、不恢复已退役的历史编排体系；仅限文档同步、规则维护、原型维护与经确认的必要修复。
5. **审计凭据**：历史版本取回凭据保持有效——`baseline-reset-pre`（`a35870d`）、`docs-reset-pre`（`8ee3d05`）；历史删除记录与 REQ-V2 冻结表见线上 `04 历史压缩总结` §4/§6/§7。
