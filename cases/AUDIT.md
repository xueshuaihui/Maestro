# 用例库覆盖与交互一致性审计

> 审计对象：`cases/` 全库（61 簇 261 场景）
> 基准文档：`docs/02_产品需求规格说明书.md`、`docs/03_信息架构与页面交互规格.md`、`docs/prototype/maestro_v3_2_prototype.html`、`docs/prototype/maestro_v3_3_supplemental_pages.html`
> 审计日期：2026-12-15

## 0. 结论摘要

三句话：

1. **需求层是真覆盖**：91/91 需求都有专属场景断言，不是「引用即覆盖」。
2. **页面层此前是假覆盖**：`INDEX.md` 的 30/30 只统计「有多少场景引用了该页号」，不区分是否断言该页界面。实测 5 个页面零专属用例、4 个页面弱覆盖、11 个簇挂错页面。**本轮已补齐 7 簇 35 场景并修正 11 处错挂。**
3. **交互设计层有三个硬冲突**，不是用例写错，是规格与原型互相矛盾，需要拍板后才能定稿。

| 维度 | 审计前 | 审计后 |
| --- | --- | --- |
| 需求覆盖 | 91/91 | 91/91 |
| 页面专属覆盖 | 25/30（5 页零覆盖） | **30/30** |
| 簇数 / 场景 | 50 / 196 | **61 / 261** |
| 页面错挂 | 11 处 | 0 |
| 状态口径 | 22 簇写「五态」，非规格九态 | **已全部迁到九态**（30/30 页），lint 硬校验 |
| 命令断言 | 0 / 143 | 0 / 143（未修，见 §4） |

## 1. 页面覆盖：从「有引用」到「有专属断言」

`case_lint` 的 `page_matrix` 只按 `page` 字段计数。一个簇写上 `page: P22`，就会让 P22 在覆盖表里显示「9 个场景」，哪怕这 9 个场景断言的全是数据库迁移和 SBOM。这是指标设计缺陷，导致覆盖表虚高。

按语义重新归属后，真实的缺口是：

### 1.1 零专属用例的页面（本轮已补）

| 页面 | 页面真实职责 | 此前挂着什么 | 补的簇 |
| --- | --- | --- | --- |
| P05 团队编辑器 | 三步编辑、主备优先级、保存产新版本 | TC-007（员工档案，应属 P08） | TC-121 |
| P10 执行中心 | Run 列表八字段、四类节点计数 | TC-064（ACP 协议协商） | TC-122 |
| P12 节点分配面板 | 候选、CLI 可分配性、会话四模式、两种保存 | TC-017（Worktree，应属 P20） | TC-123 |
| P13 员工活动面板 | 五类宿主事件、私有推理不可见 | TC-023（审批）、TC-038（脱敏） | TC-124 |
| P22 运行队列 | 七队列、阻塞原因、六动作、租约释放 | TC-035/045/087（迁移、SBOM、导出） | TC-125 |

### 1.2 弱覆盖的页面（本轮已补）

| 页面 | 缺什么 | 补的簇 |
| --- | --- | --- |
| P26 Issue 中心 | 九类动作、理由与权限、Defect 不混状态机 | TC-126 |
| P23 通知中心 | 七类聚合、四维过滤、批量已读、OS 开关 | TC-127 |

### 1.3 页面错挂（已修 11 处）

| 簇 | 原 page | 改为 | 理由 |
| --- | --- | --- | --- |
| TC-007 | P05 团队编辑器 | P08 员工档案 | 断言的是员工字段隔离 |
| TC-011 | P03 需求详情 | P12 节点分配 | Prepared Assignment 属于分配面板 |
| TC-017 | P12 节点分配 | P20 代码工作区 | Worktree/分支/租约属于工作区 |
| TC-019 | P16 产物与事件 | P21 缺陷返工 | QA 缺陷界面在 P21 |
| TC-020 | P11 执行视图 | P21 缺陷返工 | Rework Cycle 界面在 P21 |
| TC-021 | P15 中断恢复 | P21 缺陷返工 | 返工超限升级在 P21 |
| TC-023 | P13 员工活动 | P22 运行队列 | 审批待办属于 P22 Approval Pending |
| TC-064 | P10 执行中心 | P14 任务会话详情 | ACP 协商是协议层，落在会话详情 |
| TC-035 | P22 运行队列 | none | 数据库迁移无界面 |
| TC-045 | P22 运行队列 | none | SBOM 是构建产物，无界面 |
| TC-087 | P22 运行队列 | none | 导出清单校验无专属界面 |

为此 `page` 字段新增 `none` 合法值（纯后端/构建/协议能力），`case_lint` 跳过其页面存在性校验与覆盖统计。这是 schema 的必要修正：此前逼着把无界面用例硬塞进某个页号，正是覆盖表虚高的直接原因。

## 2. 状态口径：规格九态 vs 用例「五态」

`docs/03` §12.2 要求每个页面实现九个基础状态：

> Initial Loading、Refreshing、Empty、Error/Retry、Permission Denied、Conflict/Version Mismatch、Offline/Daemon Disconnected、Partial Data、Disabled/Unsupported Capability

执行中页面另需六态：Running、Waiting Input、Cancelling、Interrupted、Dispatch Unknown、Completed。

实际情况：**22 个簇写「五态」**，且各簇的五态内容互不相同（有的塞了「不存在」，有的用「定义损坏」）。规格九态里明确缺失的是：

- **Refreshing**：0 处。规格要求刷新时不清屏、保留旧数据，这是可用性硬要求。
- **Partial Data**：0 处。部分数据不可用时要标明，否则用户会以为看到的是全量。
- **Offline / Daemon Disconnected**：仅 3 处（TC-024、TC-084），且只覆盖「事件流断线」，不是页面级断线态。
- **Waiting Input（界面态）**：0 处。规格 §13.4 有 `waiting_human`，界面侧从未断言。

本轮新增的 7 个簇已按规格九态写（P13 因是执行中页面写了十三态）。旧 22 簇的五态见 §5 ——**均已迁移**。

另外一处命名撞车：**「五态」被复用成两个含义**。TC-003「五态分离」指的是 CLI 的 `discovered / adapter_supported / authenticated / healthy / assignable`（PRD-CLI-009），TC-001.S05「五态齐备」指的是页面状态。同一个词两个意思，读用例的人必然误解。**已改称「五层状态分离」**，页面侧统一称「页面九态」。

## 3. 规格与原型的三处硬冲突

这三处不是用例能自行决定的，需要产品拍板。

### 3.1 新建需求是四步还是五步（冲突明确）

| 出处 | 说法 |
| --- | --- |
| `docs/03` §12 P02 | **五步**：需求信息 / 工作流 / 团队 / 节点执行人映射 / 预检确认 |
| `docs/03` §15 原型覆盖范围 | 「新建需求**四步**向导」 |
| 原型 HTML 实际 | **四步**：step1 需求信息、step2「为本次需求选择工作流和团队」（合并）、step3 节点映射、step4 预检 |

`docs/03` 自己前后矛盾，TC-005 跟了 §12 写五步。

这不是格式问题：四步意味着工作流与团队在同一屏选，用户无法先定工作流再看团队是否覆盖角色；五步可以在选团队时就带着角色覆盖提示。**影响的是预检阻断的时机**——TC-009 断言的「缺失角色在工作流选定后立即暴露」只有五步才成立。

**已定：以五步为准（2026-12-15 拍板）。** V3.2 原型已拆成五步（step2 工作流 / step3 团队 / step4 映射 / step5 预检），
`docs/03` §15 已从「四步」改为五步并说明分屏理由，TC-005 补 S06 断言分屏与角色缺口的出现时机。

### 3.2 P24–P29 六页没有交互原型

`docs/03` §18 写「V3.3 补充 HTML 原型覆盖 P17–P29」，§19 写「P17–P29 页面交互示意见 v3.3」。

实测 `maestro_v3_3_supplemental_pages.html` 只有 20 KB，仅含 **P17–P23 七页**的骨架，**P24 执行时间线、P25 产物中心、P26 Issue、P27 Decision、P28 Knowledge、P29 Context Pack 六页完全没有原型**。文件里 `Context Pack` 出现 0 次、`supersedes` 0 次、`Defect` 0 次。

后果：TC-070/076/078/079/081/084/120/126 这些簇里对界面元素的断言（「列表七项」「详情六项」「五态」）**全部是从文字规格推测的，没有可对照的交互设计**。它们不是错的，但没有设计依据，实现出来一定是各写各的。

**已修：** v3.3 补充原型已补齐 P24–P29 六页（时间线、产物中心、Issue、Decision、Knowledge、Context Pack），
从 20 KB 扩到 33 KB，`Context Pack` / `supersedes` / `Defect` 均有实际交互示意。用例断言现可与原型对照。

### 3.3 V3.2 原型缺规格要求的入口

| 规格要求 | 原型实现 |
| --- | --- |
| P00「手动添加路径」 | 0 处 |
| P00「启用/禁用」（命令 `cli.enable`） | 0 处 |
| P12「保存 Prepared」（§15 声称已覆盖） | `Prepared` 0 次 |
| P00 CLI 五层状态名 | 0 处（可能用中文表述） |

TC-004.S02 断言「六个操作各自可重入且幂等」，其中添加路径与启用在原型中不存在。按 §18「原型不代表真实实现、规格是权威」，用例应以规格为准——但需要补原型，否则前端没有交互依据。

## 4. 最严重的结构性缺口：命令断言为 0

`docs/03` §12.3 给出 18 个页面对 `contracts/commands.yaml` 的精确命令映射，并在末尾写明：

> UI 不直接更新状态；每个按钮必须调用对应命令并依据响应/事件刷新。

§19 再次强调：「每个按钮的正式行为必须映射到命令契约并通过 TC 验收」。

实际：**`contracts/commands.yaml` 定义了 143 个命令，`cases/` 全库提及 0 个。** 规格里 151 处页面→命令引用全部悬空。

这带来三个真实风险：

1. **实现可以绕过契约**：前端直接改本地 store 就能让所有界面断言通过，用例发现不了。
2. **幂等性无人验收**：`idempotency_policy` 要求所有 mutating 命令带 `idempotency_key`，资源更新还要带 `expected_version`。这是 P03/P05/P06/P07/P09/P12/P17–P21 全部写操作的前提，196 个场景没有一个断言它。
3. **事件驱动刷新无人验收**：规格要求「依据响应/事件刷新」，意味着界面不能轮询猜状态。TC-024.S04 断言了「投影可重算，界面不自造状态」，但没有落到「哪个按钮发哪个命令、听哪个事件」。

**已修（轻量版已落地，2026-12-15）。** 数字先修正一处：§12.3 与 §20 两张映射表合计引用的是 **131 个命令 + 20 个事件**，不是「151 处命令」；另外 12 个命令（`db.*`、`system.*`、`diagnostics.export`、`executionLog.append`、`agentClient.*`、`handoff.accept/consume`）与 5 个事件本来就不挂页面，是 CLI/运维通道。

做法：簇级新增 `commands` / `events` 两个字段，`case_lint` 加三条硬校验——声明项必须在契约里存在、必须在该簇 `page` 的映射行内、映射行里的每一项必须至少被一个簇认领。59 簇全部登记，孤儿归零。

**仍未做**：场景级 `steps[].command`，逐步断言「点这个按钮 → 调这个命令 → 带幂等键 → 听哪个事件刷新」。这是真正可执行的验收，留到接命令层时做。

## 5. 状态机覆盖：六个只覆盖了两个半

`docs/03` §13 定义六个状态机：

| 状态机 | 覆盖情况 |
| --- | --- |
| 13.1 Work Item 九态 | **无专属簇**。`draft→configured→ready_to_run→running→waiting_human/blocked→ready_for_acceptance→accepted→delivered` 加 `cancelled`，其中 `ready_to_run`、`ready_for_acceptance`、`accepted`、`delivered`、`cancelled` 五个态无任何断言 |
| 13.2 Team Definition | TC-008/TC-121 覆盖 `draft→published`，**`deprecated` 无断言** |
| 13.3 Workflow Definition | TC-112 覆盖 `draft→published`，**`deprecated` 无断言** |
| 13.4 Node Task | TC-016/TC-123 覆盖主链，异常分支 **`skipped` 无断言**，`blocked`/`cancelled` 仅间接 |
| 13.5 Assignment | TC-011/TC-123 覆盖 `prepared→preflight→locked`，`released`/`failed` 偏弱 |
| 13.6 员工会话 | TC-013/TC-124 覆盖完整 |

Work Item 九态是最该补的一块：它串起整个产品主线（提需求 → 配好 → 跑 → 等人 → 验收 → 交付），却没有任何一个簇断言「状态怎么迁移、非法迁移怎么办、取消后还能不能重开」。

**已修（2026-12-15）**：Work Item 九态 → TC-128；Team/Workflow 的 `deprecated` → TC-130；Node Task 的 `skipped` → TC-131。

补的过程中发现一件比「用例没写」更根本的事：这三条边**在契约里没有命令**。规格 §13.2/§13.3 写了 `published → deprecated`，但 `commands.yaml` 只有 `team.publish` / `workflow.publish`，没有 `deprecate`；§13.4 列了 `skipped`，但没有 `task.skip`。也就是说状态机画得出来、命令调不出来，用例写多少都只能是红的。

这三条按用例驱动流程处理：用例先立（TC-130/131，status 全 red，notes 写明契约缺口），契约随后按用例补——**已完成（契约 1.7.0）**：`team.deprecate` / `workflow.deprecate` 走 `$defs/DeprecateAsset`，`task.skip` 走 `$defs/TaskSkip`，另加 `asset.version.deprecated` 事件。补齐时动的是六处载体：`commands.yaml`、`events.yaml`、`ipc.schema.json`（标题 + 3 个 `$defs`）、Rust `lib.rs` 与 `supervisor_live.rs` 的版本断言、`EXPECTED_CONTRACT_VERSION`，外加两个守卫里的命令/事件/`$defs` 计数。用例仍为 red——**契约先行只解决「有没有这个方法名」，不解决「实现了没有」**。

## 6. §14 十条异常边界：7 条真覆盖，3 条不足

| # | 边界 | 状态 |
| --- | --- | --- |
| 1 | 团队缺角色不可确认执行方案 | TC-009 ✓ |
| 2 | 同一员工分配并行节点给提示 | TC-010 ✓ |
| 3 | 团队成员被停用 | TC-114 △ 只断言「新派发跳过」，缺「未启动节点需重新映射」与「运行中节点走中断恢复」 |
| 4 | 团队定义被改，快照不变 | TC-006/TC-121 ✓ |
| 5 | 工作流定义被改，Run 用旧版 | TC-006 ✓ |
| 6 | CLI 启动前失效 | **不足**。TC-003.S03 说认证过期回退、TC-123.S03 说不可用禁止保存，但没有簇正面断言「Assignment 保持可编辑且不创建 Session」 |
| 7 | CLI 运行中断连 | TC-025 ✓ |
| 8 | 员工在其他 Work Item 执行 | △ 只有同 Work Item 并行（TC-010），跨 Work Item 未断言 |
| 9 | 仅本次需求 | TC-005 ✓ |
| 10 | 保存到库 | TC-005 ✓ |

## 7. §16 十七条验收用例：17/17 全覆盖

这是唯一一个完全扎实的维度，逐条都能落到具体场景：

| 验收 | 场景 | 验收 | 场景 |
| --- | --- | --- | --- |
| V32-01 | TC-005.S01 | V32-10 | TC-011.S02 |
| V32-02 | TC-005.S01 | V32-11 | TC-012.S01 + TC-013.S01 |
| V32-03 | TC-008.S01 | V32-12 | TC-007.S02 |
| V32-04 | TC-113.S01 | V32-13 | TC-025.S04 |
| V32-05 | TC-005.S01 + TC-009 | V32-14 | TC-025.S04 + TC-013.S03 |
| V32-06 | TC-009 | V32-15 | TC-006.S01 |
| V32-07 | TC-010 | V32-16 | TC-023.S02 |
| V32-08 | TC-001.S03 + TC-011.S01 | V32-17 | TC-018.S04 |
| V32-09 | TC-011.S02 | | |

## 8. 待办与优先级

| 优先级 | 事项 | 工作量 | 归属 |
| --- | --- | --- | --- |
| ~~P0~~ | ~~拍板四步/五步~~ | ✓ 五步，原型与规格已对齐 | 已完成 |
| ~~P0~~ | ~~补 P24–P29 六页原型~~ | ✓ 六页已补 | 已完成 |
| ~~P1~~ | ~~新增 Work Item 九态簇~~ | ✓ TC-128 | 已完成 |
| ~~P1~~ | ~~补 §14 第 3/6/8 条边界~~ | ✓ TC-129 | 已完成 |
| ~~P1~~ | ~~簇级 `commands` 字段 + lint 校验~~ | ✓ 59 簇全部登记，孤儿归零 | 已完成 |
| ~~P1~~ | ~~页面九态全覆盖~~ | ✓ 30/30 页，lint 硬校验 | 已完成 |
| ~~P2~~ | ~~Team/Workflow `deprecated`、Node Task `skipped` 补断言~~ | ✓ TC-130 / TC-131 | 已完成 |
| ~~P2~~ | ~~「五态」重命名~~ | ✓ CLI 侧改称「五层状态分离」 | 已完成 |
| ~~P0~~ | ~~补 `team.deprecate` / `workflow.deprecate` / `task.skip` 三个命令~~ | ✓ 契约 1.7.0（146 命令 / 61 事件 / 243 `$defs`） | 已完成 |
| **P0** | 实现上一条的三个命令并让 TC-130 / TC-131 / TC-112.S05 转绿 | 3 天 | 工程 |
| P1 | 1.7.1 就地正式化 `SystemStatus` 三个诊断字段（`event_cursor` / `last_append` / `outbox`），同步放宽两处 `SystemStatus` 字段集守卫 | 0.5 天 | 工程 |
| P1 | 场景级 `steps[].command`，落幂等键与 `expected_version` 验收 | 3 天 | 工程 |
| P2 | 12 个系统级命令、5 个事件在契约里显式标注不挂页面 | 0.2 天 | 工程 |

## 9. 复现方式

```bash
.venv/bin/python3 scripts/case_lint.py --strict    # 结构、引用、覆盖
.venv/bin/python3 scripts/case_map.py --write      # 四象限缺口
cat cases/INDEX.md                                  # 簇表 + 页面覆盖
```

命令断言缺口的复现：

```bash
.venv/bin/python3 - <<'PY'
import yaml, glob
cmds = {c['method'] for c in yaml.safe_load(open('contracts/commands.yaml'))['commands']}
txt = ''.join(open(f, encoding='utf-8').read() for f in glob.glob('cases/*/*.yaml'))
print(len(cmds), 'commands,', sum(1 for c in cmds if c in txt), 'referenced by cases')
PY
```
