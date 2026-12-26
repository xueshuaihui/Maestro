# 交互原型（prototype）

本目录**仅保留终版**：`maestro_v6_demo.html` —— 单文件、零依赖、零外链、打开即用，按 `docs/01` 的四条硬口径与 `docs/04`–`docs/07` 重建的 V2.0 **可执行规格**。**交互口径以它为准**（文档与原型冲突时改文档，见 `docs/11` §3 D-R4）；代码实现以 `docs/` 与 `contracts/` 为准——原型能点不等于代码实现了。

## 它是什么

- **开工是一次提交**：一句话 → 草案（流程 / 验收 / 人 / 工具）→ 四检（`goal` / `route` / `crew` / `env`）→ 开工。**必填 0 个**；改一处用一句话说，真命中原句并留痕。第二式「表单式」是**一屏**（标题 / 描述 / 验收 / 流程 / 映射 / 策略 + 底部一次提交），没有步骤条，与对话式共用同一份草案对象。
- **≤90 秒可当场验证**：开工页顶部常驻「必填 0 · 输入 N 次 · 点击 N 次 · 已用 T 秒 · 目标 ≤ 90 s」，随操作实时递增；开工时定格并写进成功条；超 90 s 变红。
- **四检四种红都能当场构造**：缺标题（`goal`）、验收不足 2 条（`acc`）、**单岗位无人（`crew`，默认演示：前端岗位没人 → 只红「前端实现与自测」1 个节点）**、0 健康 CLI（`env`）各有按钮，点完对应项变红、给具体原因、开工按钮禁用；另设**次级压力态**按钮 `crewAll`「团队只剩 QA → 7 节点缺岗」。
- **执行器只有本机外部 CLI**：5 条真实状态（discovery / health / auth / adapter 四列分开），**没有内置执行引擎、没有兜底**；0 个健康 CLI → `env` FAIL、不产生 Run。空机（0 CLI）是本机初始态，接入 ≥1 个后才可开工。
- **每个节点都解释"为什么是它"**：解析顺序 = 节点显式指定 > 草案固定 > 自动；实现类节点按 `IDE+4 / terminal+2 / resume+1 / 无文件-3` 上浮。任一节点「详情」可看到员工 / CLI / 员工会话 / 宿主 session id / 轮次 / 耗时 / 产物 / 事件时间线。
- **会话是两层**：员工会话（员工 × 需求）× 宿主会话（某个 CLI 的 session id）；工种间同行会话带轮次与 token 预算，三个出口：收敛成决策 / 未收敛升级 / 无结论关闭必须落 outcome。中断后换 CLI 恢复：员工会话 ID 不变、宿主 session id 新建、`attempt + 1`。
- **知识只能提不能自批**：业务库与技能库分设，候选 → 审核（岗位 owner 必选 + 失效条件）→ 批准 → 失效。三条候选入口：peer 会话关闭（`source=peer`）/ 交接完成（`source=handoff`）/ 缺陷关闭（`source=defect`）。改源产物（验收 3 → 4 条）→ 条目自动 `stale` 并从 ContextPack 剔除；预览逐条给来源、适用范围、命中原因、token。

不连接 daemon / SQLite / ACP / git，数据全部是文件内静态模拟；每个数字与状态名都能在 `docs/01`、`docs/04`–`docs/07` 找到依据（页面内每处口径都带 `docs/NN` 出处标记）。

## 8 页清单

| # | 页面（hash） | 讲什么 |
|---|---|---|
| 1 | `#/launch` 开工 · 对话式 | 一句话 + **计时条**（必填/输入/点击/已用）+ 四检 chip；空机时 `env` 红 + 空机引导条 |
| 2 | `#/draft` 开工 · 草案与四检 | 流程/验收/人/工具 + 四检 + **四种红按钮** + 9 节点逐行（执行人、工具、**理由**、**详情**）+ 一句话修订 + 开工成功条（用时定格 / 会话预估 / 已审知识带入 4 条 / 候选预估）+ **9.9 s / 10.1 s 撤回边界** |
| 3 | `#/wizard` 开工 · 表单式 | 第二式：**一屏**落表（标题 / 描述 / 验收 / 流程 / 映射 / 策略）+ 底部一次提交，产出同一份草案 |
| 4 | `#/run` 运行现场 | 9 节点（8 Agent + 1 人工）状态、员工会话 / 宿主 session id / 耗时 / 事件时间线；**重派两条路径**（未派发原地改 `assignment_no` 不变 / 已派发先中止再建 `assignment_no+1`）、**换 CLI 恢复**、三条候选入口 |
| 5 | `#/executors` 执行器 | 5 条本机 CLI 的四列状态、能力矩阵与权重、逐节点解析预览、全部不健康模拟、接入引导 |
| 6 | `#/sessions` 会话 | 宿主会话与同行会话、逐轮转录、封存（追加轮次与沉淀为候选同时禁用）、发起同行会话、两轮无结论升级、关闭必落 outcome、**沉淀为知识候选** |
| 7 | `#/knowledge` 知识 | 业务库/技能库分设、候选 → 审核 → 批准 → 失效、Agent 自批被拒、**改源产物构造 stale**、ContextPack 预览（逐条来源/适用范围/命中原因/token + 剔除区 + `content_hash`） |
| 8 | `#/setup` 接入与设置 | **空机首次接入**（0 CLI → 扫描 5 个候选 → 接入 → 回开工，计时从头走）、接入命令、执行器目录维护、"没有内置执行器"硬口径 |

## 演示路线（顶部「演示路线」8 步）

① 空机：0 个 CLI（开工页 `env` 红）→ ② 一句话 + 计时器 → ③ 四检与四种红（缺标题 / 验收不足 / 单岗位无人 / 0 健康 CLI，另有「压力态：团队只剩 QA」）→ ④ 改一处 + 节点详情八项事实 → ⑤ 第二式：一屏表单 → ⑥ 开工 + 9.9 s / 10.1 s 撤回边界 → ⑦ 运行现场：两条重派路径 + 换 CLI 恢复 → ⑧ 三条候选入口 + stale + ContextPack 为什么带入。

每步自带状态设置，可单独跳页；想自己走就按 1→8 点左侧导航（导航共 8 条）。

## 自检命令

```bash
# 1) 语法 / 标签闭合 / console error / 裂图 快检（0 错即通过）
python3 <SKILL_DIR>/scripts/shot.py prototype/maestro_v6_demo.html

# 2) HTML 解析 + 逐段 node --check（文档契约守卫，顺带守住 prototype/README.md 的本地链接）
.venv/bin/python tests/test_document_contracts.py

# 3) 文档索引与哈希对账
.venv/bin/python scripts/docs_lifecycle.py --verify
cd docs && shasum -a 256 -c SHA256SUMS.txt
```

只读探针 `window.__v6`：`pages()` / `page()` / `state()` / `draft()` / `checksMap()` / `checkReason()` / `ready()` / `reason(nodeId)` / `tool(nodeId)` / `launched()` / `run()` / `runNode(nodeId)` / `facts(nodeId)` / `metrics()` / `healthy()` / `knowledge()` / `candidates()` / `sessions()` / `errors()`。

**探针现状：49 条全绿**（`prototype/probes/a..g.js`，7 个场景：a 计时/两式/四红/10 s 边界 10 条；b 空机→接入 7 条；c 运行现场 5 条；d 会话与知识审核 5 条；e stale/ContextPack/路线 6 条；f 执行器/会话详情/cite/90 s/一次提交 5 条；g 本轮补强 11 条），console error 0。

```bash
python3 prototype/probes/run_all.py            # 全跑，49/49
python3 prototype/probes/run_all.py a g        # 只跑指定场景
DOUBAO_SHOT=/path/to/shot.py python3 prototype/probes/run_all.py   # 指定自检器
```

每个关键控件带 `data-req="REQ-V2-NN"`（40 处，覆盖 `docs/12` 的 24 条需求）；审查方 `grep -o 'data-req="REQ-V2-[0-9][0-9]"'` 即可与文档逐条对齐。

## 发布对账（终版）

- 文件：`prototype/maestro_v6_demo.html`，**2,031 行 / 146,864 B**，sha256 `5e11a01064aa5b1a011c9ed6a6c350b15cdee9fedc38de00faaab8ef93cb30fa`
- 线上：app `app_17mpndhh9jr` · release **`7723651428151397306`**（`status=finished`；`+export` 取回 `index.html` 与本地 `cmp` 逐字节一致，两侧 sha256 相同）
- 上一条（已被本次覆盖）：release `7723571130824625361` / sha `de2c3d1e…`（crew 红已是单岗位无人，但耗时还是常量、ContextPack 无预算预设、弹窗无焦点管理）；再上一条 `7723554829864455131` / `490a70e0…` 已属旧口径，勿引用
