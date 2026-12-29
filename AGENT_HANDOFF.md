# Agent 交接提示词（第一阶段 I0–I8 续接执行）

> **用途**：交接给下一任主 agent，使其无需翻阅上一会话即可接续推进 Maestro 第一阶段。本文件是**交接提示词与当前状态快照**，不替代事实来源；接任后仍须以看板、线上知识库、`.rules/` 与仓库代码为准。
> **交接时间**：2026-12-30 00:05（GMT+8）｜**交出方**：上一任主 agent 会话（2026-12-29）｜**接收方**：下一任主 agent
> **基线**：仓库 `/Users/xuesh/www/Maestro`，分支 `main`；**代码基线 HEAD** `97dfcb062e9681369c294b361685c6a466838706`（本会话全部实现、验证与合并均基于此）；交接文档提交 `2265fa83`（仅新增本文件与 `handoff/` 快照，无代码改动，已推送 `origin/main`）；当前最新 HEAD 以 `git log -1 --oneline` 为准，工作区干净。
> **必读顺序**：本文件 → [AGENT_TASK_CLAIM.md](AGENT_TASK_CLAIM.md)（职责边界、看板机制、SOP）→ [PCR-RULING-2026-12-29.md](PCR-RULING-2026-12-29.md)（裁决台账）→ [.rules/README.md](.rules/README.md) / [.rules/engineering.md](.rules/engineering.md) → [BUILD.md](BUILD.md) → 看板与线上「00」。
> **位置说明**：本文件与 `handoff/` 置于仓库根，不加入 `.rules/`（`.rules/` 文件集由 `scripts/rules_lifecycle.py` 与 `tests/test_rules_contract.py` 钉死，新增文件会触发规则集漂移）。

---

## 0. 接任启动提示词（主 agent 可直接整段复用）

```text
你是 Maestro 第一阶段（I0–I8）的主 agent，接续上一任主 agent 的工作，职责是进度把控、质量把控与维护管理 subagent，不是实现者。

【交接入口（先读）】
- 仓库根 /Users/xuesh/www/Maestro 的 AGENT_HANDOFF.md（本文件：当前基线、已完成卡、待办、环境陷阱、交接材料索引）
- 再读 AGENT_TASK_CLAIM.md（主 agent 职责边界 §2、看板机制 §3、每轮 SOP §4、切片 DoD §5、授权 §8）
- 裁决台账 PCR-RULING-2026-12-29.md（DP-01/DP-02 PCR 裁决 + PCR-2A 名额裁决；后续裁决追加于此）

【必读事实来源】
- 任务状态与领取：WorkBuddy 项目任务看板（唯一事实来源，136 张卡：48 张 I<N>-T<NN> + 8 张 DP-01–DP-08 + 80 张历史卡）
- 产品设计与现状三态：飞书线上知识库 https://my.feishu.cn/wiki/H7CPwyUTLiVER2k7fgQcZwTinfe（现状数字只写线上「00」）
- 操作口径：仓库 .rules/README.md、.rules/engineering.md、AGENT_TASK_CLAIM.md、PCR-RULING-2026-12-29.md
- 实现事实：src-tauri/、src/、contracts/、migrations/、data/；交互基准：prototype/web（8 页，代码不移植）
- 构建与验证命令：BUILD.md
- 当前基线：main HEAD 97dfcb062e9681369c294b361685c6a466838706（= origin/main，工作区干净）；契约 1.12.0 / 156 命令 / 62 事件 / 262 $defs；注册面 83；迁移 0001–0008

【硬职责边界】
- 你只做：盘点与解锁判定、看板状态维护、派发与管理 subagent、方案裁决、独立证据复核、关键交接会签、三态回填、阻塞上报、获批改动的提交与远程推送。
- 你不写、不做：业务代码、契约/迁移改动、技术方案正文、补测执行、真机驱动、缺陷修复、评审结论正文。
  实现、验证、修复、设计与审核一律派给上下文隔离的独立 subagent 实例完成，你只裁决与记录。
- 你不代任何成员认领任务，不预设 assignee_ids 与泳道标签，不把执行任务挂到自己名下。

【任务领取与推进机制】
- 看板四态：待开始 / 进行中 / 暂停 / 完成；所有推进必须在看板落账，禁止以聊天记录或本地文件替代。
- 解锁条件：任务可开工 ⇔（豁免 I0 或所属 DP 方案已 APPROVE）∧ 全部前置任务已完成 ∧ 涉及交接已会签 ∧ 证据绑定被测 HEAD SHA。
- 实施批次：G0 → I0 → (I1 ∥ I2) → I3 → (I4 ∥ I5) → I6 → I7 → I8；关键交接 I1-T01→I1-T02、I3-T02→I4-T01、I5-T01→I6-T01，I8-T01 为最终汇聚点。
- 每轮循环：读取看板 → 判定可开工集合 → 切「进行中」→ 派发独立 subagent → 跟踪进度与阻塞 → 独立复核证据 → 回填执行记录并切「完成」→ 登记会签解锁下游 → 按授权回填线上「00」。
- subagent 管理：Designer（方案）、Reviewer（独立审核/CR）、Implementer（单卡实现与修复）、Client Verifier（真机验证）四类实例互不复用；设计≠审核，实现≠验证/复核；每实例登记角色、绑定卡号、HEAD SHA、结论并保持上下文隔离；否决或失败后换新实例重派。
- 验收口径：轻量切片制 DoD（契约先行 → 实现 → 活守卫 → 真实客户端证据绑定 HEAD SHA → 合并 → 三态回填线上「00」），状态如实标注 PASS / FAIL / BLOCKED / NOT_TESTED / UNSUPPORTED；修复后以新 SHA 重跑受影响验证。
- Git 与推送纪律：实现走 `feature/<TASK-ID>/<claim-id>` 分支；已获授权的最小必要改动按切片及时提交并推送远程，推送前跑受影响守卫，不夹带未获批基线变更；合并回 main 后按新 HEAD SHA 复跑受影响验证。
- 禁止：恢复六门全绿前置或 8 角色常驻分工；未 APPROVE 的 DP 覆盖任务开工；越出 PCR 裁决改动冻结契约计数/版本载体/已应用迁移/空转表/活守卫与 CI 锚定；用 IPC/mock/自测/守卫替代真机 Client PASS；静默改基线。

现在先核对 AGENT_HANDOFF.md §1–§5 与看板状态，输出「可开工集合 / 阻塞项 / 本轮 subagent 派发计划与实例编号」，再按依赖顺序推进。
```

---

## 1. 当前基线快照（2026-12-30 00:05）

| 项 | 当前值 | 说明 |
|---|---|---|
| 仓库 / 分支 | `/Users/xuesh/www/Maestro` / `main` | 工作区干净，无未提交改动 |
| HEAD / origin/main | 代码基线 `97dfcb062e9681369c294b361685c6a466838706`；交接文档提交 `2265fa837c9c944a65c3bd26b885c3a86d4ceba5` | 两侧一致，工作区干净；`97dfcb06 fix: mount role library under org container (I2-T01)` 为最后一次代码提交；`2265fa83` 仅新增交接文档与 `handoff/` 快照 |
| 契约版本 | `1.12.0` | 四载体一致：`contracts/commands.yaml`、`contracts/events.yaml`、`contracts/ipc.schema.json`、`contracts/schema.sql`（由守卫校验） |
| 冻结契约计数 | `156` 命令 / `62` 事件 / `262` `$defs` | **未升版**；`tests/test_document_contracts.py` 钉死 |
| 已注册命令数 | `83`（`COMMANDS: [&str; 83]`，`src-tauri/desktop/src/lib.rs`） | 83 = `role.updateDraft`（PCR-2A 判归 I2-T01）；`cli.healthCheck` 尚未注册 |
| 迁移链 | `0001`–`0008` | `0007` 冻结、`0008` 一次性；**未新增 `0009`**（DP-02 PCR-3 暂缓） |
| 冻结真机场景 | 仅 `tests/scenarios/CLIENT-SMOKE-01.json` | 不得改写；新增场景须按裁决落地并过守卫 |
| 工具链 | rustc/cargo `1.98.1`、node `22.23.4`、pnpm `12.5.1`、typescript `5.9.3` | `ops/ledger/toolchain-versions.json` 已补回 `workspace_members`（7 crate）；`check_toolchain.py` PASS |
| 守卫状态 | 全绿（交出前最后一次在 HEAD `97dfcb06` 复跑） | 见 §6 命令清单；含 `rules_lifecycle --verify`、`cargo fmt --check`、前端 typecheck/test/lint |
| 线上文档版本 | 「00 现状盘点」rev4、「02 迭代规划与映射」rev7（含 §11.4）、`01` rev5、`03` rev3、对齐稿 rev23 | 线上「00」已回填 I0 出口口径；**I1-T02 / I2-T01 的实测三态尚未回填线上「00」** |

**看板总量**：136 张（历史 V2.0 卡 80 张均完成；第一阶段 48 张 `I<N>-T<NN>` + 8 张 `DP-01`–`DP-08`）。
**第一阶段进度**：已完成 10 张（I0 全部 5 张 `I0-T01`–`I0-T05`、`DP-01`、`DP-02`、`I1-T01`、`I1-T02`、`I2-T01`）；待开始 46 张（40 张 I 卡 + 6 张 DP 卡）。

---

## 2. 本轮（2026-12-29）已完成卡与提交台账

### 2.1 提交台账（均在 main，已推送 origin/main）

| SHA | 内容 | 归属 |
|---|---|---|
| `ba86df6c` | 固化第一阶段执行授权、PCR 裁决台账与 I0 出口口径变更（`AGENT_TASK_CLAIM.md`、`PCR-RULING-2026-12-29.md`、`README.md`、`BUILD.md`、`.rules/` 三篇 + 索引哈希） | 物料 |
| `a9b1f717` | `fix: restore workspace_members in toolchain manifest (DP-02 PCR-4)`（仅 `ops/ledger/toolchain-versions.json`，不改脚本与 pin） | `I0-T05` |
| `0c385717` | `feat: 8-page navigation shell and persistent multi-panel layout (I1-T02)`（8 页替代 14 组、`MultiPanelShell`、`maestro.ui.layout.v1`、改写 TC-001、保留 `/diagnostics` 与 `CLIENT-SMOKE-01`） | `I1-T02` |
| `9b8a2500` | `style: fix rustfmt drift in migrations test (CI fmt gate)`（修复 `migrations.rs:1058` 基线格式漂移） | CI 修复 |
| `361d59d5` | `docs: rule PCR-2A registration slot 83 belongs to I2-T01 role.updateDraft` | 裁决 |
| `ceb5642c` | `feat: activate role qualification subset checks (I2-T01)`（激活 `role.updateDraft` 82→83、fail-closed 资格子集校验、ACL/permissions/build.rs 同步） | `I2-T01` |
| `81f5679b` | `fix: make role draft publish reachable and refresh-safe (I2-T01)`（`role.list`/`role.get` additive `draft_version_id`、发布按钮可达、组件测试） | `I2-T01` |
| `97dfcb06` | `fix: mount role library under org container (I2-T01)`（`App.tsx` 新增 `isOrg` 分支挂载 `RoleLibraryPage`） | `I2-T01` |

> 更早基线：`fe57c26b feat: claim` 为上一会话起点；`baseline-reset-pre`=`a35870d`、`docs-reset-pre`=`8ee3d05`。

### 2.2 已完成卡状态与交付物

| 卡片 | 看板状态 | 真机/核对绑定 HEAD | 核心结论与限制 | 交付物（仓库内快照 + 本地证据） |
|---|---|---|---|---|
| `I0-T01` | 完成 | `fe57c26b` | 冻结场景 `CLIENT-SMOKE-01` 真机 PASS（`real_client_operation=PASS`）；键盘与其余核心路径 `NOT_TESTED` | `handoff/phase1/I0-T01-client-verification.md`、`handoff/gates/I0-T01-gate.json`；本机 `evidence/I0-T01/` |
| `I0-T02` | 完成 | `fe57c26b` | 缺口补测定性：ACP Resume / Permission / Cancel `UNSUPPORTED`×3、错误恢复 `BLOCKED`×1，零 Client PASS；缺口清单移交 `I5-T04`/`DP-05` | `handoff/phase1/I0-T02-acp-gap-retest.md`；本机 `evidence/I0-T02/probe/`（无 `gate.json`） |
| `I0-T03` | 完成 | `fe57c26b` | `cli_installations` 四列 ↔ 总纲六态映射表（静态 18 项：PASS 3 / FAIL 11 / UNSUPPORTED 4，运行时 `NOT_TESTED`）；作为 `I2-R05`/`DP-01`/`DP-02` 输入 | `handoff/phase1/I0-T03-cli-six-state-mapping.md` |
| `I0-T04` | 完成 | 前序会话 | Handoff 字段对照总纲 §3.7 八项 | 前序工作区产出（已归档于看板记录） |
| `I0-T05` | 完成 | `a9b1f717` | node pin 对齐 PASS；`check_toolchain.py:74` KeyError 已按 PCR-4 修复；Windows per-user `UNSUPPORTED`、原型 104 条断言 `BLOCKED`/复跑 `NOT_TESTED`（验收责任移交 `I8-T04`/`DP-08`，不删项、不标 PASS） | `handoff/phase1/I0-T05-env-win-prototype.md` |
| `DP-01` | 完成（设计冻结） | `fe57c26b` | 8 页完全替代 14 导航组的四方映射、零迁移/隐式单组织、`project.*` 零增量回退、ADR-0016；PCR-01–04 已裁 | `handoff/phase1/DP-01-design.md` |
| `DP-02` | 完成（设计冻结） | `fe57c26b` | 角色/员工/团队边界、CLI 六态与 `cli.healthCheck` 7 处链路、I0-T02/I0-T05 风险纳入；PCR-1–6 + PCR-2A 已裁 | `handoff/phase1/DP-02-design.md` |
| `I1-T01` | 完成 | `fe57c26b` | 四方页面映射与路由上下文冻结；H-1（`I1-T01`→`I1-T02`）会签已登记；旧 14 路由重定向兼容保留至 `I8-T04` MVP 发布验收；I1 真机场景命名 `CLIENT-I1-01`～`03` 待实现后冻结 | `handoff/phase1/I1-T01-four-way-mapping-frozen.md` |
| `I1-T02` | 完成（PASS 附限制） | `0c385717` | `CLIENT-SMOKE-01` 真机 PASS + 8 页/3 组/折叠/详情/持久化重启恢复/P00 落点探针 PASS；**同页刷新 `BLOCKED`**、**旧 14 路由重定向 `NOT_TESTED`**、右侧宽度调整 `NOT_TESTED`；默认 HOME 旧包覆盖风险已单列（隔离 HOME 补证） | `handoff/phase1/I1-T02-client-verification.md`、`handoff/gates/I1-T02-gate.json`（fp `37838ba3…3f02c`）；本机 `evidence/I1-T02/` |
| `I2-T01` | 完成（PASS 附限制） | `97dfcb06` | 角色库入口、`role.create → role.updateDraft → role.publish`、重启后 `draft_version_id` 恢复、双窗口 `VERSION_CONFLICT` 真机 PASS；**资格子集/空资格 GUI 负向 ④a/④b `BLOCKED`**（`EmployeeLibraryPage`/`TeamLibraryPage` 未挂载），验收责任随挂载移交 `I2-T02`；`tests/test_role_qualification_subset.py` 11 项 PASS | `handoff/phase1/I2-T01-client-verification-r2.md`、`handoff/gates/I2-T01-r2-gate.json`（fp `f6e33ed7…d64d215`）、`handoff/gates/I2-T01-r2-builtin-gate.json`；本机 `evidence/I2-T01-r2/` |

> **独立实例原则执行情况**：本轮所有实现、CR、真机验证与复审均由上下文隔离的独立 subagent 完成；所有 REVISE 均另派新实例修订并由新 Reviewer 复审；实例台账见看板评论与各报告。

---

## 3. 已裁决事项与红线（接任后必须遵守）

裁决全文见 [PCR-RULING-2026-12-29.md](PCR-RULING-2026-12-29.md)，要点：

| 范围 | 裁决 | 执行含义 |
|---|---|---|
| DP-01 PCR-01 | **驳回契约升版，采用零增量回退** | 维持 `1.12.0/156/62/262`；`project.*`(4) 与 `notification.*`(6) 已声明；全局搜索用已注册命令组合 |
| DP-01 PCR-02 | 批准改写 TC-001 与导航测试 | **保留 `/diagnostics`、`/diagnostics/design-system` 与 `Dev / Diagnostics` AX 标题及 `CLIENT-SMOKE-01`** |
| DP-01 PCR-03 | 批准 V7 History 归 `I1-T05` | `work` 页第 7 tab「历史」；`org`/`knowledge` 在 I1 仅作容器，不实现 I2/I11 业务 |
| DP-01 PCR-04 | 批准 `tray-icon` feature、托盘图标与 `ExitRequested` 钩子 | 兑现 ADR-0016（关窗隐藏托盘、显式 Quit 受控停止），配置最小增量 |
| DP-02 PCR-1 | **驳回契约升版** | `cli.healthCheck` 已声明，只补 7 处实现链，不改契约计数/载体 |
| DP-02 PCR-2 | 批准注册面 `82→83` 并同提交同步 ACL/permissions/capabilities/build.rs | 已在 `I2-T01` 落地；**PCR-2A 裁定 83 名额归 `role.updateDraft`** |
| DP-02 PCR-2B（**待裁**） | `cli.healthCheck` 若启用需再增 1 个注册名额（`83→84`）及 ACL 同步 | **获批前 `I2-T05` 不得改注册面**；按 `I2-T05` 依赖可先推动六态派生/UI 部分，但不得借位夹带 |
| DP-02 PCR-3 | **暂缓 `0009` 迁移与 schema `1.9.0`** | 六态由 `I0-T03` 映射派生 + `cli.healthCheck` 刷新；真机确需新列时再提新 PCR |
| DP-02 PCR-4 | 批准独立修复 `check_toolchain.py:74` 字段漂移 | 已补回清单 `workspace_members`，不改脚本与 pin；新 HEAD 已复跑守卫 |
| DP-02 PCR-5 | 不新增员工六要素命令/列/迁移 | 用 `employee_profiles` 现有列语义映射；新增命令/列须新 PCR |
| DP-02 PCR-6 | 分层验收 | `I2-T05` 覆盖六态派生 + `cli.healthCheck` + 本机真机五态；S3–S5 真实 Host×OS×版本证据保持 `NOT_TESTED`，完整矩阵归 `I8`/`DP-08` |
| 场景/键盘 | 原则批准新增 DP-02 冻结场景、不动 `CLIENT-SMOKE-01` | 仓库现仅 `CLIENT-SMOKE-01`；新增场景与 `ALLOWED_ACTIONS` 扩展须落地并过守卫 |
| I0 出口口径变更 | 项目负责人已同意 | Windows per-user 与 104 条断言验收责任移交 `I8-T04`/`DP-08`，不删项、不标 PASS；线上「00」/「02」§11.4 已回填 |
| 授权 | 已授权实际代码改动、本地提交并及时推送远程 | 范围限已冻结 DP 方案 + PCR 获批项；新 PCR / 口径外线上写入仍须项目负责人确认 |

**不可触碰红线**：
1. 不改冻结契约计数 `156/62/262`、版本载体 `1.12.0`、已应用迁移 `0001`–`0008`、空转表、活守卫与 CI 锚定（PCR 获批项除外，且按裁决范围落地）。
2. 不删减/改写冻结场景 `tests/scenarios/CLIENT-SMOKE-01.json`，不保留 `/diagnostics` 的破坏性改动。
3. 不把 `UNSUPPORTED` / `BLOCKED` / `NOT_TESTED` 写成 PASS；不用单测、IPC、mock、截图审阅、守卫通过顶替 Client PASS；不伪造 `gate.json`。
4. 不清理或修改用户真实 HOME / 数据库（尤其是默认 HOME 下的旧运行包与 `maestro.db`）。
5. `.rules/` 改动必须 `python3 scripts/rules_lifecycle.py --sync` 后 `--verify`；禁止本地重建 `docs/`。
6. 页面码 `P00–P18`、`I<N>-T<NN>`、`DP-*` 不进业务界面文案。

---

## 4. 待推进任务与解锁判定

### 4.1 当前可开工（前置已满足，可立即派发）

| 卡片 | todo_id | 前置 | 关键范围 / 注意点 |
|---|---|---|---|
| `I1-T03` 隐式单组织与组织总览 | `r0153d` | `I1-T02` 完成、DP-01 已 APPROVE | 不建多租户表；组织状态、项目概览、待办、最近活动来自真实数据；`#/overview` 真实化，替换容器占位 |
| `I1-T06` 全局搜索、通知中心入口与托盘退出策略 | `rL3Ol2` | `I1-T02` 完成、DP-01 已 APPROVE | 搜索命中真实数据（PCR-01 零增量，用已注册命令组合）；兑现 ADR-0016（PCR-04 已批 `tray-icon`）；通知中心入口 |
| `I2-T02` 员工档案能力与不绑 CLI 规则 | `rda16O` | `I2-T01` 完成、DP-02 已 APPROVE | PCR-5 不新增命令/列/迁移（现有 `employee_profiles` 列语义映射六要素）；创建时不选 CLI；**承接 `I2-T01` ④a/④b 资格负向真机验收**：挂载 `EmployeeLibraryPage`/`TeamLibraryPage` 并在新 HEAD 重验资格子集/空资格负向路径，不删项、不标 PASS |

### 4.2 前置阻塞（待上游完成）

| 卡片 | 阻塞于 |
|---|---|
| `I1-T04` 项目工作空间与 `project.*` 激活 | `I1-T03` |
| `I1-T05` Work Item 七视图容器与详情面板（含 V7 History） | `I1-T04`、`I3-T02` |
| `I2-T03` 团队管理与多对多成员关系 | `I2-T02`（`I2-T01` 遗留的资格负向验收需在此或 I2-T02 闭环） |
| `I2-T04` 组织架构树与员工详情视图 | `I2-T03` |
| `I2-T05` CLI 六态发现与执行资源视图 | 依赖 `I0-T03` 已满足、DP-02 已 APPROVE；**唯一门禁：PCR-2B（`COMMANDS 83→84` + ACL）待项目负责人裁决** |
| `DP-03`–`DP-08` | 待开始；按看板依赖与 §3.2 逐包核对后派 Designer → Reviewer → 主 agent 裁决冻结 |
| `I3`–`I8` 全部任务 | 所属 DP 未 APPROVE（`I3` 待 `DP-03`、`I4` 待 `DP-04`、`I5` 待 `DP-05`、`I6` 待 `DP-06`、`I7` 待 `DP-07`、`I8` 待 `DP-08`）；`I8-T04` 另承接 I0 移交的 Windows per-user 与原型 104 条断言 |

### 4.3 需要主 agent 先处理的事项

1. **PCR-2B 裁决**：`I2-T05` 启用 `cli.healthCheck` 需新增注册名额 `83→84`（`lib.rs`、ACL/permissions/capabilities/build.rs、`ipc.test.ts` 等同步）。先向项目负责人报批；获批后补记 `PCR-RULING-2026-12-29.md`（或追加新台账）并解锁。
2. **线上「00」三态回填**：`I1-T02`（PASS 附限制）与 `I2-T01`（PASS 附限制 + 资格负向 ④a/④b BLOCKED）尚未回填线上「00」；按授权范围/项目负责人确认后经 `lark-cli` 追加并回读校验。
3. **`DP-03`–`DP-08` 方案门禁**：按批次规划派 Designer 撰写技术方案、独立 Reviewer 审核、主 agent 裁决冻结；未 APPROVE 前覆盖任务不得开工。
4. **新增冻结场景沉淀**：PCR 原则同意新增 DP-02 场景与保留 `CLIENT-SMOKE-01`，但仓库目前只有 `CLIENT-SMOKE-01`；后续真机 DoD 需要按裁决新增场景文件（并保持 `client_harness.py` 校验与守卫兼容），不得用 `CLIENT-SMOKE-01` 顶替。
5. **`I0-T05` / `I0-T02` 移交项**：已按 I0 出口口径变更落账；`I5-T04` / `DP-05` 需承接 ACP 缺口清单，`I8-T04` / `DP-08` 承接 Windows per-user 与 104 条断言。

---

## 5. 真机验证与环境陷阱（接任后极易踩坑，必读）

1. **默认 HOME 旧运行包覆盖风险**：默认 HOME 下 `~/Library/Application Support/local.maestro.desktop/runtime/updates/state/active.json` 仍指向已激活旧运行包 `rt-e2e-2 1.4.5`，客户端 stderr 输出 `[maestro-update] serving rt-e2e-2 1.4.5`，**真实 GUI 运行的是旧包 UI 而非 HEAD 内置前端**。
   - 验证 HEAD 内置 UI 时，用**同一 release 二进制 + 隔离临时 HOME** 启动（如 `HOME=$(mktemp -d /tmp/maestro-...-home.XXXXXX)`），以 stderr 含 `serving built-in UI` 为准；结束后清理临时 HOME，**不得清理/修改用户真实 HOME 与数据库**。
   - 已沉淀做法见 `handoff/phase1/I1-T02-client-verification.md`、`handoff/phase1/I2-T01-client-verification-r2.md` 及本机 `evidence/I1-T02/probe/`、`evidence/I2-T01-r2/probe/`。
2. **真机 harness 用法**：
   - `--scenario` 传**文件路径** `tests/scenarios/CLIENT-SMOKE-01.json`（传裸 ID 会报 `scenario file does not exist`）。
   - `python3 scripts/client_harness.py --scenario tests/scenarios/CLIENT-SMOKE-01.json --head <40位SHA> --evidence-dir /Users/xuesh/www/Maestro/evidence/<TASK>`
   - `--build auto` 检测 stamp 并重建真实 release 二进制；构建共享 `~/.maestro/cargo-target`，耗时数十秒属预期。
   - `ALLOWED_ACTIONS = ("press", "dump_read", "screenshot")`（`scripts/client_harness.py:73`），**无键盘注入**；需要按键/鼠标时用 `scripts/keyctl.swift` 或 probe 目录下的独立 Swift 工具（如 `axmouse.swift`）驱动真实 GUI，不调用业务 IPC/API。
   - 校验：`python3 scripts/gate_record.py --check --out evidence/<TASK>/gate.json --head <40位SHA> --required-method real_client_operation`
3. **已知真机限制（不得写成 PASS）**：
   - 顶栏 `↻ 刷新` 仅调用 `refreshStatus("none")` 刷新 daemon 状态（`src/src/app/App.tsx`），不是 WebView 重载；同页刷新（Cmd+R）在 release WKWebView 无效，`I1-T02` ③e 仍为 `BLOCKED`。
   - 旧 14 路由重定向在 GUI 无地址栏/DevTools 下不可测，`I1-T02` ⑤ 仍为 `NOT_TESTED`；右侧详情宽度调整 `NOT_TESTED`。
   - `I2-T01` ④a 资格子集、④b 空资格负向因 `App.tsx` 未挂载员工/团队页而 `BLOCKED`，已移交 `I2-T02`。
4. **证据目录**：`/Users/xuesh/www/Maestro/evidence/<TASK>/` 为机器本地证据（`.gitignore` 忽略 `/evidence/`，约 400MB+，含截图/日志/探针脚本/编译工具），**不要 `git add`**；仓库内交接快照见 `handoff/gates/` 与 `handoff/phase1/`。
5. **证据绑定规则**：每次修复/合并后必须用**新 HEAD SHA** 重跑受影响验证；旧 SHA 的 `gate.json` 不得顶替。`gate.json` 内 `pr_head_sha`、二进制内嵌 commit（`strings` / `.maestro-build-stamp.json`）与 GUI `Commit=` 必须一致。
6. **后台/环境操作**：不要删除用户文件或数据库；临时目录用完清理；探针可用只读 SQLite 查询检查 `maestro.db` 状态，但不得写库或清理历史 `workflow_runs`。

---

## 6. 验证命令速查（交出前均已在 HEAD `97dfcb06` 复跑通过）

```bash
cd /Users/xuesh/www/Maestro

# Rust（cwd=src-tauri）
(cd src-tauri && cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace)

# 前端
pnpm --dir src run typecheck
pnpm --dir src test          # 含 node --test 与组件测试（test:components）
pnpm --dir src run lint
pnpm --dir src build

# 仓库根守卫（11 项）
python3 scripts/check_toolchain.py
python3 scripts/lint_sql.py
python3 scripts/ci_plan_sync.py
python3 scripts/check_licenses.py
python3 tests/test_document_contracts.py
python3 tests/test_schema_invariants.py
python3 tests/test_doc_encoding.py
python3 tests/test_launch_gates.py
python3 tests/test_installer_smoke.py
python3 tests/test_ci_plan_sync_guard.py
python3 scripts/rules_lifecycle.py --verify
python3 tests/test_role_qualification_subset.py    # I2-T01 新增活守卫

# 规则集改动后
python3 scripts/rules_lifecycle.py --sync && python3 scripts/rules_lifecycle.py --verify
```

> 若出现失败，先区分「本次改动引入」与「基线既有抖动」，如实记录，**不得改守卫或弱化断言凑绿**。

---

## 7. 交接材料索引

### 7.1 仓库内（随本次提交版本化，`handoff/`）

| 路径 | 内容 |
|---|---|
| `AGENT_HANDOFF.md` | 本交接提示词 |
| `handoff/phase1/*.md` | 本轮全部 11 份阶段交付物快照（I0 报告、I0-T03 映射、DP-01/DP-02 方案、I1-T01 冻结映射、I1-T02 / I2-T01 真机报告、PCR 裁决台账） |
| `handoff/gates/*.json` | 关键 `gate.json` 快照：`I0-T01`、`I1-T02`、`I2-T01`（首轮 `81f5679b`）、`I2-T01-r2`、`I2-T01-r2-builtin`（隔离 HOME 内置 UI） |
| `handoff/DATA-INDEX.md` | 交接数据与本地证据索引（含指纹、覆盖范围与限制） |

### 7.2 本机绝对路径（未入 git，机器本地）

| 路径 | 内容 |
|---|---|
| `/Users/xuesh/www/Maestro` | 代码仓库（代码基线 `97dfcb06`，交接文档提交 `2265fa83`；最新 HEAD 以 `git log -1` 为准） |
| `/Users/xuesh/www/Maestro/evidence/` | 真机证据原件：`I0-T01/`、`I0-T02/probe/`、`I1-T02/`、`I2-T01/`、`I2-T01-r2/`（截图、AX dump、日志、probe 脚本；~400MB） |
| `/Users/xuesh/WorkBuddy/2026-12-29-20-02-37/output/phase1/` | 原交付物工作目录（与 `handoff/phase1/` 同源） |
| `/Users/xuesh/WorkBuddy/2026-12-29-20-02-37/.workbuddy/memory/2026-12-29.md` | 上一会话工作日志（含三轮执行记录） |
| `/tmp/maestro_online/` | 上一会话拉取的线上文档缓存（可能被清理，以飞书线上为准） |

### 7.3 线上入口（飞书，`lark-cli`）

- 线上知识库根：`https://my.feishu.cn/wiki/H7CPwyUTLiVER2k7fgQcZwTinfe`（固定 6 篇，不新增子页；本地不留 `docs/`）
- 关键 obj_token（详见 `.rules/feishu-cli.md`）：
  - `00` 现状盘点 `OKENdwrRHopVlkxgX3ocWEJLnNe`（现状数字唯一来源）
  - `01` 产品总纲 `R8PDdGdwzoz8YVx7PcYcRPSbnTT`
  - `02` 迭代规划与映射 `MiC9dQW41oChI5xW9gwcZjmknWf`
  - `03` 领域模型与架构 `NdUVd01SdoY7OBxwqF4cnnFBnVg`
  - 对齐稿 `S2ZDwsma8ig2FGkXn4XcrdGJnpd`
- 命令：`export PATH="/Users/xuesh/.npm-global/bin:$PATH"; lark-cli docs +fetch --doc <obj_token> --doc-format markdown`；写入后用同命令回读校验。

---

## 8. 接任首轮建议动作（检查清单）

1. `git -C /Users/xuesh/www/Maestro fetch origin && git status --short && git log --oneline -2 && git rev-parse HEAD origin/main` 确认两侧一致、工作区干净，且 HEAD 从 `2265fa83`（交接文档提交）起、代码基线为 `97dfcb06`；跑一遍 §6 守卫与测试确认基线仍绿。
2. 读看板（`mcp__wb-issues__todo_list`），核对 §4 的 46 张待开始卡与 10 张已完成卡状态无漂移；核对线上「00」rev 与 §1 一致。
3. 建本轮 subagent 实例台账；按 §4.1 并行派发 `I1-T03`、`I1-T06`、`I2-T02` 的实现（各卡独立 Implementer → 独立 Reviewer CR → 独立 Client Verifier 真机 → 独立 Reviewer 核证 → 主 agent 合并推送并回填看板）。注意 `I2-T02` 必须承接 `I2-T01` ④a/④b 真机重验。
4. 就 **PCR-2B**（`cli.healthCheck` 的 `83→84` 注册名额与 ACL 同步）向项目负责人报批；获批前不启动 `I2-T05` 注册面改动。
5. 对 `DP-03`–`DP-08` 按看板依赖逐包派 Designer → Reviewer → 主 agent 裁决；未冻结前不开工 I3–I8。
6. 向项目负责人确认线上「00」对 `I1-T02` / `I2-T01` 的三态回填口径后，经 `lark-cli` 写入并回读校验。
7. 所有新卡闭环按 `AGENT_TASK_CLAIM.md` §3.3 写回执行记录；分支 `feature/<TASK-ID>/<claim-id>` 推送并在合并后以新 HEAD 复跑受影响验证。

---

## 9. 遗留与待确认事项（勿当作已完成）

| 项 | 现状 | 下一步 |
|---|---|---|
| PCR-2B（`I2-T05` / `cli.healthCheck` 注册名额 `83→84`） | **待裁决** | 主 agent 报项目负责人；获批后记入裁决台账并解锁 `I2-T05` |
| 线上「00」/「02」对 `I1-T02`、`I2-T01` 三态回填 | **未写入**（仅报告内建议） | 待确认口径后 `lark-cli` 追加 + 回读校验；不得写成无条件 PASS |
| `I2-T01` 资格 GUI 负向 ④a/④b | `BLOCKED`（已移交 `I2-T02`） | `I2-T02` 挂载员工/团队页后在新 HEAD 重验 |
| `I1-T02` 同页刷新 ③e / 旧 14 路由重定向 ⑤ / 右侧宽度 | `BLOCKED` / `NOT_TESTED` | 如后续需闭环，走新场景/可测入口，不得用单测顶替 |
| I0 移交项：`I0-T02` ACP 缺口、`I0-T05` Windows per-user 与 104 条断言 | 已按 I0 出口口径变更移交 | `I5-T04`/`DP-05` 与 `I8-T04`/`DP-08` 承接；保持 `UNSUPPORTED`/`BLOCKED`，不删项、不标 PASS |
| 默认 HOME 旧运行包 `rt-e2e-2 1.4.5` | 仍激活，未清理（用户环境） | 真机探针继续用隔离 HOME；如需清理需项目负责人确认 |
| 新增冻结场景（DP-02 场景、I1 命名 `CLIENT-I1-01`～`03`） | 原则已批，尚未落地文件 | 实现后按裁决新增并通过 `client_harness.py`/守卫校验 |
| 历史 feature 分支 | 本地与远程保留若干已合并 feature 分支 | 可按需清理，但不阻塞执行 |
