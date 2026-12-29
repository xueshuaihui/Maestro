# Maestro 项目级规则（.rules/）

> **生效日期：** 2026-12-28（执行态更新 2026-12-29）｜ **当前状态：** 2026-12-28「当前版本暂停」已解除，第一阶段 I0–I8 执行中。
> 新产品设计、迭代规划与历史档案已同步至飞书知识库，本地 `docs/` 下线；项目级规则集中维护在 `.rules/`，新原型源码保留在 `prototype/`。

## 现行项目指令（2026-12-29 生效，所有成员与 Agent 必读）

1. **事实来源**：产品设计/路线/现状三态只看飞书线上知识库（现状数字只写线上 `00`）；操作口径看本目录 `.rules/`；实现以仓库代码与契约为准；交互基准看本地 `prototype/web`。
2. **启动与执行口径**：以飞书「第一阶段需求与任务规划（I0–I8 · 对齐稿）」（<https://my.feishu.cn/wiki/S2ZDwsma8ig2FGkXn4XcrdGJnpd>）为第一阶段基线，一次性推进 I0–I8 共 48 张 `I<N>-T<NN>` 任务卡；采用轻量切片制，不恢复六门全绿前置与 8 角色常驻分工；旧 `AGENT_EXECUTION_GUIDE.md` / `docs/tasks/tasks.yaml` / `REQ-V2-NN` 编号全部作废。
3. **按依赖顺序领取（不预指派）**：看板 48 张 `I<N>-T<NN>` 与 8 张 `DP-01`–`DP-08` 门禁卡均不预设 `assignee_ids` 与泳道标签，成员按依赖图与实施批次依次领取；关键交接 `I1-T01→I1-T02`、`I3-T02→I4-T01`、`I5-T01→I6-T01` 由主 agent 登记会签，`I8-T01` 为最终汇聚点。
4. **技术方案关口**：不逐卡设方案；完整大功能按 `DP-01`–`DP-08` 方案包先由 Designer subagent 设计、独立 Reviewer subagent 审核、主 agent 裁决冻结，未 `APPROVE` 不得开工实现；`I0-T01`–`T05` 豁免独立方案审批，作为方案包输入。
5. **主/subagent 分工**：主 agent 只做进度、依赖解锁、方案裁决、证据复核、三态回填与阻塞上报，不写业务代码与方案正文；Designer / Reviewer / Implementer / Client Verifier 四类 subagent 实例相互独立，设计≠审核、实现≠验证复核。
6. **DoD**：契约先行（三处同步、additive-only、版本载体一致）→ 实现与活守卫 → 真实客户端证据绑定 HEAD SHA 并经非实现方独立复核 → 合并 → 回填执行记录并更新线上「00」三态；`PASS / FAIL / BLOCKED / NOT_TESTED / UNSUPPORTED` 如实标注。
7. **执行授权与 PCR 门禁（2026-12-29 项目负责人裁定）**：已授权实际代码改动、本地提交并及时推送远程；同意 I0 出口口径变更（Windows per-user 与原型 104 条断言验收责任移交 `I8-T04`/`DP-08`，线上「00」/「02」§11.3 同步回填，不删项、不标 PASS）。PCR 裁决以仓库根 `PCR-RULING-2026-12-29.md` 为唯一本地台账；主 agent 只管控与记录，业务代码仍由独立 Implementer 实例按 `feature/<TASK-ID>/<claim-id>` 分支执行，不得越出裁决范围改动冻结基线。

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
| `README.md` | 本索引；现行项目指令、执行态声明与事实来源分工 |
| `feishu-cli.md` | 飞书 CLI 的应用规则：身份、空间、节点 token 映射、读写命令、转义与回读校验 |
| `online-docs.md` | 线上知识库 6 篇子页面的集合、三态与更新治理口径 |
| `prototype.md` | 原型本地维护规则：为何留本地、与生产栈边界、运行方式 |
| `engineering.md` | 从总纲/迭代规划抽离的工程执行纪律与执行态冻结边界 |
| `FILE_INDEX.txt` / `SHA256SUMS.txt` | 规则集索引与哈希清单（自动生成，勿手改） |

## 维护规则

1. **本地不恢复 `docs/`**：所有产品文档只维护在线上知识库；本地只保留 `.rules/`、`prototype/` 与代码契约。
2. **规则变更走索引守卫**：改完 `.rules/*.md` 后运行 `python3 scripts/rules_lifecycle.py --sync` 重建 `FILE_INDEX.txt` + `SHA256SUMS.txt`，并用 `python3 scripts/rules_lifecycle.py --verify` 校验。CI 中的 `rules_lifecycle` 与 `ci_plan_sync` 守卫会拒绝规则集漂移。
3. **线上文档变更走飞书 CLI**：按 `feishu-cli.md` 操作，禁止以本地文件副本替代线上单源；节点 token 变更须同步更新 `feishu-cli.md` 的映射表并重算规则哈希。
4. **执行态纪律**：2026-12-28 暂停已解除，按线上对齐稿 §7–§9 与 `engineering.md` §5 的按依赖顺序领取、技术方案包门禁和主/subagent 分工推进，采用轻量切片制；不恢复已退役的历史编排体系与六门全绿前置，不改动冻结契约计数/版本载体/已应用迁移/空转表/活守卫与 CI 锚定，基线变更一律走 Plan Change Request。
5. **审计凭据**：历史版本取回凭据保持有效——`baseline-reset-pre`（`a35870d`）、`docs-reset-pre`（`8ee3d05`）；历史删除记录与 REQ-V2 冻结表见线上 `04 历史压缩总结` §4/§6/§7。
