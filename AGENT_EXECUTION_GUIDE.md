# AGENT_EXECUTION_GUIDE.md — Maestro 唯一研发执行入口

**文档版本：** V2.4.0-proc2（2026-12-15，用例库机械化：页面九态、命令/事件归属、契约缺口登记；根目录待办并入迭代目录）  
**适用对象：** 单机主 Agent Orchestrator、所有 Subagent、人工 Reviewer  
**权威原则：** 远程默认分支最新已合并 Commit 是公共研发基线；主 Agent 只负责协调，具体工作必须委派给 Subagent。

> **事务层唯一规范：** `docs/46_任务事务成本优化与快速推进方案.md`（PROC-001）。本文件与 PROC-001 在"状态载体、门禁分级、评审轮次、并发工位、证据失效判据"上冲突时，以 PROC-001 为准。产品目标、任务集、AC、客户端验证要求、契约 additive-only 原则不受影响。

## 0. 项目阶段顺序

`PROJECT_BOOTSTRAP → I0.1 → I1.1 → I1.2 → I1.3 → I1.4 → I1.5 → I1.6 → I1.7 → I1.8 → V1.0 Release Gate → I1.9 → I2.0`

I0.1 是新项目第一个产品研发迭代；I2.0 是 V1.0 之后增强阶段。文档版本号不是产品迭代号。

## 1. 最重要的角色规则：主 Agent 是 Orchestrator，不是 Worker

单机只有**一个**主 Agent，以 `project_orchestrator` 身份运行（`controller_role` 见 `.maestro/bootstrap-assignments.yaml`）：
- 负责项目初始化、Kickoff、全局进度、任务领取顺序，以及把任务分配到本机的 `workstations` 个工位（默认 2）。
- 主 Agent 不得直接实现产品代码/Spike/测试代码，不得亲自充当自己 Implementer 的独立 CR/QA/E2E，不得自行合并或清理分支。
- 主 Agent 一旦启动就持续调度：**不得在第一个任务结束后退出**（`continuous_execution.never_stop_only_because_one_task_is_done`）。只有候选耗尽且无可细化项、需要人类决策、或 runtime probe 不通过时才停，停之前必须输出阻塞原因与已完成的交接。
- 需求细化、架构、实现、Code Review、QA、E2E/端测、集成/合并/分支清理必须创建独立 Subagent Session 或独立 Agent CLI 子进程执行。

权威详细规则：`docs/41_主Agent持续调度与Subagent编排规范.md`；决策/任务细化规则：`docs/42_任务细化决策分级与人类审批边界.md`；角色/流水线路由：`docs/43_标准研发工种角色模板与任务路由矩阵.md`；机器配置：`.maestro/agent-orchestration.yaml`。

### 1.1 开始前必须检测 Subagent Runtime

检测当前 CLI 是否具备 `spawn`、`wait/join`、独立 Session、传递受限上下文、收集结构化结果、独立 Worktree 和 `controller_continuation`（子 Agent 返回后主控循环继续）的能力。将每一项实测值写入本机 `.maestro/local-worker.yaml`，auto-detect/unknown 不算 PASS。优先 Native Subagent；不支持时可启动独立 Agent CLI 子进程，但必须按 `.maestro/local-worker.yaml` 的 `cli_process` 写入该 CLI 实测的 executable/argv/prompt/result/wait/session 参数，并完成双子进程演练，不得猜测命令行参数。探测报告模板见 `docs/templates/runtime-probe-report.md`。探针结论以 `runtime_probe.status` 为准，只有 `verified` 才允许开工；`unknown`/`auto-detect` 一律视为不通过。

如果二者都不支持 Spawn/Join/独立 Session/独立 Worktree，或无法保持主控持续循环/从 Run Ledger 恢复：报告 `BLOCKED_SUBAGENT_RUNTIME_UNAVAILABLE` 或 `BLOCKED_CONTROLLER_CONTINUATION_UNAVAILABLE`，不得由主 Agent 自己代做实现、CR、QA 或端测。可以继续只读调查并给出需要切换的 Runtime 能力，不得假称满足本流程。

### 1.2 启动自检与模式开关（每次会话开始）

1. 读 PROC-001 §0（目标冻结）、§0.1（单机拓扑）、§3（事务链）、§4（事件格式）。
2. 检查六个脚本是否存在：`state_append.py`、`state_project.py`、`dor_precheck.py`、`gate_record.py`、`velocity_report.py`、`resume.py`。**缺任何一个 → `MODE=LEGACY`**，先执行 PROC-001 §9 的 P-001…P-012，期间不得开始产品任务。
3. 两条命令必须 exit 0 才可 `MODE=EVENT`：`python3 scripts/state_project.py --check`、`python3 tests/test_main_branch_claim_protocol.py`。
4. 在 `docs/iterations/<迭代>-session.md` 顶部写一行并每次汇报带上：
   `MODE=EVENT|LEGACY @ <sha> <utc> | machine=<alias> | workstations=<n> | tier_c_client_gate=<per_task|iteration_smoke>`
5. 迁移首个动作：`python3 scripts/state_append.py --import --from-tasks-yaml` 把现有 `claimed` 投影为事件，再 `state_project.py --check` 确认等价。投影不通过前不得接受新 claim。

**策略开关**（首次启动向维护者确认一次，未确认用保守默认）：

| 项 | 默认 | 备选 | 影响 |
|---|---|---|---|
| `workstations` | 2 | 3（编译等待 <30% 时） | 并行任务数，写范围需两两不相交 |
| `tier_c_client_gate` | `per_task` | `iteration_smoke` | C 类任务客户端门粒度 |
| `review_round_cap` | 2 | — | 超过需维护者 decision brief |

两种模式不得混用同一任务；`tasks.yaml` 带 `# GENERATED` 头即表示已进入事件模式。

## 2. 全新仓库启动门禁

PROJECT_BOOTSTRAP 至少完成：远程仓库和默认分支；基线测试；README/MANIFEST/CHANGELOG/Agent Guide 版本一致；两台电脑不同 machine_alias；Git 保护策略/临时人工审核规则；首发 OS 和真实 Agent Host 条件；I0.1 Kickoff/DoR；互斥 task_pool 分配。

- `readiness=ready` 只表示任务卡的机器可读契约完整。
- `status=ready` 且当前迭代 active、依赖 Merge Commit 可达、机器 assignment/task_pool 有效，只代表可申请 Claim；最终领取成功必须在远程 `origin/main:docs/tasks/tasks.yaml` 中确认 `status=claimed`、本次 `claim_id/epoch/owner` 完全匹配。
- 单机不设第二个常驻 Orchestrator；`workstations` 个工位只由这一个主 Agent 分配。

## 3. task_pool：持续执行，不再是单任务 Worker

`.maestro/bootstrap-assignments.yaml` 每台电脑一条 assignment，包含：
- `machine_alias`：本机 `.maestro/local-worker.yaml` 中的唯一稳定别名；
- `task_id`：兼容字段，必须等于 `task_pool[0]`；
- `task_pool[]`：本机主 Agent 被授权持续调度的多个 Task ID；
- `controller_role`：`project_orchestrator` 或 `workstream_orchestrator`；
- `max_parallel_subagents`：并发子 Agent 上限。

每个 Task ID 只能属于一个机器 task_pool。主 Agent 不能领取池外任务。task_pool 只提供授权范围，不等于 Claim。池内任务只有在 active iteration、远程 main 中 status=ready、readiness=ready、全部依赖已合并、测试环境和写范围满足后才可申请领取。任务领取通过追加 claim 事件并确认其在 `origin/main` 可达才算成功（MODE=LEGACY 时按 DOC-045 的 main 状态提交）。确认之前严禁创建功能分支、Worktree 或启动 Implementer。每个父 Task 同时只允许一个活动 Implementer Worktree。**并发单位为"工位"：主拓扑为单机 `workstations` 个并行工位（默认 2，负载允许时 3），各工位写范围必须两两不相交。**

## 4. 强制持续调度循环（每任务 3 次仓库写入）

主 Agent 必须反复执行，直到 task_pool 耗尽、迭代通过、剩余任务全部依赖阻塞或触发明确人类审批/安全停机。**并发以工位为单位：单机 `workstations` 个工位（默认 2，负载允许时 3）；工位完成即可回池领下一项，不再要求整机 completed。** 已有 claim 的工位必须先恢复该任务。

1. `git fetch --prune origin`，从事件链、PR、Merge SHA 与 Run Ledger 重建现场。
2. 重建本机候选队列：远程 main 中 `status=ready`、`readiness=ready`、迭代 active、依赖 Merge SHA 可达、属于本机池、且与在跑工位写范围不相交。
3. 派只读 Planner 产出执行计划与六类矩阵；**随后必须执行 `scripts/dor_precheck.py --task <ID> --tier --conflicts` 并 exit 0**，否则不得 claim（禁止先 claim 后补写范围）。
4. 写入 claim 事件（claim 元数据 + 冻结计划 + DoR 自检摘要 + tier），push 到 `state` 分支，等 `state_validate` 通过并由 bot 合入 main。
5. `git fetch` 确认事件文件从 `origin/main` 可达、序号连续、摘要一致。未确认时禁止创建分支/Worktree/启动 Implementer。
6. **仅当 claim 事件已确认**，从含该事件的 `origin/main` 创建 `feature/<TASK-ID>/<claim-id>` 与隔离 Worktree，启动 Implementer。
7. Implementer 实现、自测、push、开 PR；功能 PR 禁止修改 `docs/tasks/state/**` 与 `docs/tasks/tasks.yaml`。
8. 独立 CR、QA、每任务 Client Operation Verifier 与适用 E2E 对同一 Head SHA 验证。**评审上限 2 轮**：第 1 轮仅 BLOCKER 阻断，MAJOR 转本迭代内关闭的 follow-up；第 2 轮只复核 BLOCKER 闭合。修复产生新 Head SHA 时，按输入指纹判定是否需要重跑，不是一律全量重跑。
9. 用 `scripts/gate_record.py` 生成单一 `evidence/gate.json`（含输入指纹与各门判定），门类别按 tier 决定（A 六门 / B 四门 / C 守卫+CR）。
10. Integration/Release Subagent 合并 PR；`git fetch` 后确认 Merge SHA 从 `origin/main` 可达。
11. 写入 complete 事件（Merge SHA、已验证 Head SHA、gate 引用），合并到 main 并确认可达；三者缺一则任务保持 `claimed`。
12. 清理远端功能分支与自有干净 Worktree，更新 session log（只写摘要与结论，不复述明细）。随后该工位返回第 1 步。

如果 Claim 已成功但执行中断，重启后必须先恢复对应工位与 PR 状态；不能新领任务。Lease 超时不自动释放，接管按 DOC-045 做维护者批准、epoch 递增和旧 Worker fencing。

允许停止条件以 DOC-041 第 4.1 节为准。任务代码合并、子 Agent 返回、PR 关闭或当前对话结束均不单独构成停止条件。

## 5. 标准工种与独立性

| 工种 | 执行者 | 禁止替代关系 |
|---|---|---|
| Planner / BA | Task Planner Subagent | 主 Agent 不直接代写专业执行计划 |
| Architect / Domain / Security | 专家 Subagent | 不能擅自修改已批准基线 |
| Implementer | Implementer Subagent | 不得审查自己的实现 |
| CR | Code Reviewer Subagent | 必须与 Implementer 是不同 Session |
| QA | QA Verifier Subagent | 必须与 Implementer 是不同 Session；负责自动化/集成/契约/回归 |
| 真实客户端操作 | Client Operation Verifier Subagent | 每任务必需；每条 AC 对应场景均通过真实客户端 GUI 操作；与 Implementer 独立 Session |
| 额外端测 | E2E/Device Tester Subagent | 负责额外多 OS/设备/真实 Host；不替代每任务客户端验证 |
| 合并/清理 | Integration/Release Subagent | 先检查 Review/QA/E2E Gate，不得绕过保护分支 |

**单机默认只开 2 个会话**：`Implementer`（实现 + 自测）与 `Verifier`（CR + 客户端门，PASS 后执行合并）。计划编制由 Orchestrator 只读完成并由 `dor_precheck.py` 机器校验；Planner/Architect/Domain/Security/E2E 按任务需要临时调用，不再是每任务固定开销。合并可由 Verifier 执行，但 **Implementer 永不评审或合并自己的 PR**，两条身份边界不因减角色而放松。

所有 Subagent 使用 `docs/templates/subagent-task.md` 接收任务、选择且仅选择一个 `docs/templates/roles/*.md` 角色模板，用 `docs/templates/subagent-result.md` 回报结果。父任务拆分使用 `docs/templates/task-execution-plan.yaml`。

## 6. 分支与 PR 生命周期

**分支纪律（2026-12-14 起强制，违反即视为流程事故）：**

1. **开发一律在功能分支上**。main 只接受"已完成"的合并，任何人不得在 main 上直接提交产品代码或半成品。分支命名 `feature/<TASK-ID>/<claim-id>`，只能在远程 main 已确认该 Claim 后创建；每个任务同一时刻只有一个功能分支和一个 Worktree。
2. **开发过程中随时提交、随时推送**。允许并鼓励小步提交（WIP 也行）、随时 `git push` 到自己的远端分支，用来防止丢工作、方便换手；"提交历史干净"不是要求，"工作不丢"才是。禁止的是把未完成的东西合进 main，不是中途提交。
3. **完全实现才合入 main**。合并前必须六门全绿（CR、自动化、集成/契约/回归、真实客户端、适用 E2E/专项、安全/性能/可访问性），且满足下方合并门禁；半成品、"先合了再补"、"CI 绿了但客户端没跑"一律不得合并。合并动作由独立 Verifier 在 PASS 后执行，Implementer 不得自合。
4. **合入后立即删除功能分支**（远端 + 本地 + 自有 Worktree）。GitHub 上未开启自动删除时由合并者手动删；删除失败要报 `cleanup_pending`，不得虚报完成。
5. **main 永远是最新且完整的**：任意时刻 `main` 必须能构建、守卫测试全绿、客户端主流程可跑。红灯必须在当天修复或回滚，不允许带着红灯过夜；`main` 落后于已合并 PR 视为合并未完成。
6. **分支存活期 = 任务存活期**。任务 `completed` 后分支必须消失；超过 7 天无提交的分支要在会话日志里写一次状态（在跑 / 等依赖 / 待接管 / 应废弃），超过 14 天无提交且无开放 PR 的按废弃处理并删除。

任务流程必须是：

`独立 Implementer → 分支上随时 commit/push → 本地自测 → PR → 独立 CR + QA + 每任务真实客户端 GUI 验证 + 适用 E2E/专项 → Finding → Fix → 新 SHA 全量必需验证重跑 → Integration Subagent 合并 → 验证 Merge SHA → main 更新并远程确认 completed → 删除远端/本地分支与 Worktree → 才允许下一次 Claim`

合并门禁：Review/CI/QA/每任务真实客户端操作/适用 E2E 全部通过；同时检查当前 Claim ID/Epoch 有效、PR 未改任务状态文件与事件目录；Reviewer/QA 绑定当前 PR Head SHA；PR 基于最新默认分支（落后即先 rebase，不吃旧 base 的绿灯）；没有阻塞 Finding/Defect；Completion Evidence 齐全。**Head SHA 改变时按输入指纹判定失效**：`src/`、`src-tauri/`、`contracts/`、`migrations/`、`Cargo.lock` 变化才触发对应门的全量重跑；台账、session log、摘要类文件变化不使证据失效。禁止 force push、禁止删除未合并且未记录原因的分支、禁止清理未知 Worktree。

## 6.1 用例驱动循环（PROC-002）

**用例是可执行单元，任务只是把用例变绿的容器。** 完整机制见 `docs/47_用例驱动开发机制.md`。

开工前必须确认要做的用例簇已存在于 `cases/<domain>/TC-nnn.yaml`。没有用例的需求不许开工——先去写用例，用例 PR 单独合并，实现 PR 随后。

每个任务的循环固定五步：

1. `case_lint.py --strict` 通过，目标场景 `status: red`。
2. 先写 contract/unit 失败测试并提交（提交信息以 `red:` 开头），再写实现转绿。
3. `client` 层场景在真机执行，产出证据。
4. `gate.json` 写入场景级结论：`{"cases": {"TC-001.S01": "PASS", ...}}`，缺项或 FAIL 不算完成。
5. `case_map.py --write` 刷新缺口账，`cases/gap-report.md` 是下一轮选题的唯一依据。

**五条硬规则：**

- 任务的 `test_ids` 必须精确到场景（`TC-001.S01`），簇级编号不再被接受为完成依据。
- 用例文件变更不得与实现出现在同一个 PR。放宽验收标准必须单独走一次评审。
- **页面九态必须齐全**。`docs/03` §12.2 的九个通用状态（初始加载 / 刷新中 / 空 / 错误可重试 / 无权限 / 冲突 / 守护断连 / 部分数据 / 禁用），每一页的 `state` 场景合并后必须全部命中。少一个就是"这个状态没有设计、也没有人验收"，`case_lint` 直接报 error。**不要用「五态」这个词**——它曾经是脚本里的死常量，不是规格。
- **命令与事件必须有人管**。簇级 `commands` / `events` 声明的每一项，必须在 `contracts/commands.yaml` / `events.yaml` 里存在，且出现在该簇 `page` 的 §12.3（P00–P23）或 §20（P24–P29）映射行内；反过来，映射行里的每一条也必须至少被一个簇认领。两边都不许漏。
- **规格写了但契约没有的，先立用例再补契约**。遇到过三处：`published → deprecated` 没有 `team.deprecate` / `workflow.deprecate`，Node Task 的 `skipped` 没有 `task.skip`。正确处理是用例先行（`status: red`，`notes` 写明缺口）+ 缺口登记到规格，再由契约轮补齐；**不得由实现方自行发明方法名，也不得因为"命令没有"就不写用例**。这三条已在契约 1.7.0 补齐（`$defs/DeprecateAsset`、`$defs/TaskSkip`、`asset.version.deprecated`），但用例仍是 red——补契约只证明方法名存在，不证明它被实现。

## 7. 任务不够细 / 出现不确定性时怎么处理

不能把所有问题直接抛给用户。先查已批准的 PRD、领域模型、ADR、架构、API/IPC/Schema、迭代计划和任务卡；再 Spawn 专业 Planner/Domain/Architect/Security Subagent 给出分析与推荐。

- D0：范围内实现细节，由 Implementer 决定并记录；不问用户。
- D1：可逆专业技术选择，由专家 Subagent 给建议，Orchestrator 协调；不问用户。
- D2：已批准计划/契约变更，由专业角色提 CR，交授权审批人。
- D3：用户范围、安全/隐私/权限、破坏性数据变更、付费依赖/许可证、生产发布等，必须人类审批。

人类问题必须附 Decision Brief：问题证据、备选方案、推荐项、影响、可逆性、回滚、受阻任务。不能只问“怎么办”。详见 DOC-042。

## 8. Git 和基线规则

- 所有跨机器公共状态必须来自远程已合并内容；不通过聊天传递任务状态。
- 每台机器独立 Clone；每个可写 Subagent 独立 Worktree/Branch。
- `collaboration_enabled=false` 表示真实目标 Git Hosting 的并发/权限/保护策略尚未验收，不能跳过 Claim 状态机或回退为“仅靠 task_pool 人工认领”。未配置并验证 main 状态写入方式时保持 BLOCKED。
- 领取和完成状态只存在于 `origin/main` 可达的 `docs/tasks/state/**` 事件链；`docs/tasks/tasks.yaml` 是投影视图（带 `# GENERATED` 头），不得手编。MODE=LEGACY 时按 DOC-045 的 main 状态提交或串行 Main State Update PR。
- 功能 PR 禁止修改 `docs/tasks/state/**` 与 `docs/tasks/tasks.yaml` 状态/Claim/Completion 字段；完成必须在实现 PR 合并后追加 complete 事件并确认从 `origin/main` 可达。
- 不允许 `git reset --hard`、`git clean -fdx`、`git push --force`，不清理不明改动。
- 下游任务依赖只有在上游 Merge Commit 可从远程默认分支到达后才算完成。

## 9. 每轮必须保留的进度记录

更新 `docs/iterations/<ITERATION>-orchestration-session.md`（首次可从 `docs/templates/iteration-orchestration-ledger.md` 复制），至少包括：task_pool、任务状态、子 Agent role/session、branch、PR URL、Head SHA、Review/QA/E2E 结果、Merge SHA、Cleanup、Blocker、下一步和交接。禁止记录私有思维链、系统提示、密钥或完整环境变量。

主 Agent 重启时必须由 Git/PR/CI/Run Ledger 重建状态；不得依赖旧聊天会话。

**异机/人工待办的唯一归档位置是迭代目录**：`docs/iterations/<ITER>/<TASK-ID>/`（如 `WINDOWS-REVERIFY.md`）。仓库根目录不再有 `todo.md` 这类游离待办文件——它曾让"当前环境做不了"的事项脱离任务与迭代上下文，也没人负责关掉。待办条目必须写清：为什么在本机做不了、在哪做、做完的判定、结果回填到哪个文件；流程内能自动完成的活一律不进这里。

## 10. 文档/代码开工检查

以下基线校验也必须由独立 `Baseline Validation Subagent` 执行；主 Agent 只收集报告，不把自己充当独立验证者。

开始前执行：

```bash
# 用例库：结构、覆盖、九态、命令/事件归属（0 error 才允许开工与合并）
.venv/bin/python3 scripts/case_lint.py --strict
.venv/bin/python3 scripts/case_map.py --write

# 文档与契约
python3 tests/test_document_contracts.py
python3 tests/test_doc_encoding.py
python3 tests/test_schema_invariants.py
python3 tests/test_i2_contracts.py
python3 tests/test_task_readiness.py
python3 tests/test_project_launch_gates.py
python3 tests/test_agent_orchestration_contracts.py
python3 tests/test_ci_plan_sync_guard.py
python3 tests/test_client_validation_contracts.py

# 客户端验证脚本自身（改动 scripts/client_harness.py 时必跑）
python3 -m unittest tests.test_client_harness
```

`client_harness.py` 的构建复用规则见 `docs/46` §3.7：共享 `CARGO_TARGET_DIR`，`--build` 默认 auto（只复用**可证明**是当前 commit 的二进制，启动前仍用 `strings` 复核内嵌 commit）。本轮自己的 `--evidence-dir` 产物不计入“工作树脏”，否则 auto 每轮都会重建。

跑一遍真实客户端链路（macOS 本机，`evidence/` 已 gitignore）：

```bash
.venv/bin/python3 scripts/client_harness.py \
  --scenario tests/scenarios/CLIENT-SMOKE-01.json \
  --evidence-dir evidence/client_harness/CLIENT-SMOKE-01
# 退出码 0 = 构建 + 启动 + AXPress + 截图 + gate.json 校验全过；报告在 <evidence-dir>/harness-report.json
```


`scripts/case_lint.py` 与 `scripts/case_map.py` 只有在仓库 `.venv` 里能跑（系统 `python3` 缺 pyyaml），用 `.venv/bin/python3` 显式调用。`pytest` 未安装，守卫脚本一律直接 `python3 tests/test_xxx.py` 执行，退出码为准。

任务变更还必须执行任务卡自身 `test_commands`、相关 migration/schema、集成和 E2E 测试。每条命令必须记录退出码，未执行不填 PASS。

## 11. 机器分池（以配置文件为准）

分池的**唯一权威是 `.maestro/bootstrap-assignments.yaml`**，本文件不复制任务 ID，避免与配文漂移。当前为 **单机拓扑**：只有一条 assignment（`dev-machine-a`）覆盖全部已领取/已完成任务，**不保留第二台机器**；并发度由本机工位数决定，不再由"分池"决定（工位分配与写范围相交检测见 §3.7，故障恢复见 §14）。任务池变更须经维护者批准后改该文件，Agent 不得自行改写。

- 新增/迁移任务进池必须由维护者批准后改该文件，不由 Agent 自行改写。
- 池是累积式的：已完成任务保留在池尾，因为守卫要求任何 `claimed`/`completed` 任务都必须属于某台机器的池。
- 分区原则：跨池依赖边尽量少、同池写范围冲突尽量少、容量尽量均衡；三条冲突时优先减少写范围冲突。

## 11.1 门禁分级（PROC-001 §3.5）

| 级别 | 触发条件 | 必需门 | 客户端门执行 |
|---|---|---|---|
| A | `contracts/`、`migrations/`、IPC/ACL、安全权限、Daemon 生命周期、跨机协作、Release Gate | 六门 | 独立 verifier 在 Head 上逐步人工执行 |
| B | 普通功能：UI、Provider、内部服务 | 四门 | harness 自动执行 + 自动截图，人审 `gate.json` |
| C | 文档、台账、内部脚本、测试基础设施 | 守卫 + CR(lite) | 迭代级 smoke（`per_task` 策略时仍每任务） |

触碰 A 类路径自动升 A，不得降级；降级需维护者在 claim 事件中签字。`real_client_operation` 永不得 `not_applicable`；每条 AC 仍必须有独立客户端场景并通过。

## 12. 最终原则

主 Agent 是调度者，不是万能 Worker。子 Agent 是具体工种执行者；PR 和 Git Merge 是协作事实来源；自动持续推进优先于频繁向用户提问；涉及用户意图、正式基线、安全、隐私和不可逆风险时才请求人类审批。任何无法满足 Subagent 独立性或 Git 证据门禁的流程必须明确 Blocked，不得伪造通过。



## 13. V1.9.2 每条验收标准的真实客户端验证与全量修复闭环

- 每张任务卡必须包含结构化 `AC-xx` 验收项；每条 AC 至少映射一个独立 Client Scenario。不得把多条 AC 合并成“整体可用”一个场景。
- Planner 在实现前必须输出 Task Execution Plan Schema V2，并填写六类完整 `verification_matrix`（CR、自动化、集成/契约/回归、真实客户端、适用 E2E/OS/Host、安全/性能/可访问性）；每项必须写 required/not_applicable、角色、理由和证据要求。真实客户端永远 required，not_applicable 必须有开发前理由。
- Planner 必须把每条 AC 场景细化为 `scenario_mode`、`preconditions`、`ui_steps`、`expected_result`、`failure_or_recovery`、`cleanup_steps`；Schema 强制校验。
- 每任务在 PR 合并前由独立 Client Operation Verifier 在准确 Head SHA 上执行全部 AC 场景。I0.1 使用与执行平台匹配的真实 Tauri Harness（macOS 用 TASK-I0.1-001；Windows 用 TASK-I0.1-009）；I1.1 以后使用 Maestro Desktop Client；后台任务通过真实客户端 Dev/Diagnostics Screen 调用实际变更路径。执行方式按 tier：A 级逐步人工操作；B 级由 Harness 自动执行并自动截图，人工审阅 `gate.json` 结论；C 级允许在迭代级 smoke 合并执行（取决于策略开关，且仍为真机）。
- CR、自动化、集成/契约/回归、真实客户端操作和适用专项任一失败即 Fix；修复产生新 Head SHA 时，**按输入指纹**（`src/`、`src-tauri/`、`contracts/`、`migrations/`、`Cargo.lock`）判定哪些门失效并重跑；指纹未变的门自动沿用，台账类改动永不触发重跑。评审轮次上限 2 轮，第 3 轮需维护者 decision brief。
- 每迭代退出前使用最新集成候选真实运行客户端完成核心流程 Demo/Smoke/Regression；有问题则 Fix、新候选、全量验证和 Demo 循环。缺证据/未运行真实客户端不得关闭迭代。详见 DOC-044。

## 14. 单机故障恢复（不保留第二台机器）

主拓扑就是单机：一台 Orchestrator + `workstations` 个工位（默认 2，上限 3）。**不常备第二台机器**，也没有日常运行的备机调度循环。`.maestro/bootstrap-assignments.yaml` 只有一条 assignment，任务在工位之间动态分配，不按机器分池；工位只是同一台机器上的并发槽位，不是第二套权限。

**恢复流程**（重启、进程崩溃、会话丢失、重装环境后重建）：

1. Clone/fetch，确认工作区干净、`origin/main` 最新。
2. `python3 scripts/resume.py` 输出未完成 claim（任务、epoch、owner）、对应分支/Worktree、开放 PR、缺失证据。**这是唯一现场来源**，不得依赖旧会话或口头描述。
3. 逐任务分流：分支有效且 PR 开放 → 继续该 PR，不重做；已合并未写 complete → 直接补写 complete 事件；分支失效或无进展 → 走第 4 步重领。
4. 重领须写 `--op takeover` 事件：旧 claim `superseded`、新 `claim_id`、`epoch+1`、批准人、原因、旧分支处置。**旧 epoch 的 push/PR/merge 一律拒绝**，不得静默覆盖。同一任务的活跃 claim 只允许 epoch 最大的那一个。
5. 之后按 §4 正常事务链推进。

**扩容流程**（临时加一个工位，或临时借用一台机器顶几天）：仅在连续 3 天待办候选 ≥3 且编译等待 <30% 时启用；领取范围仍由同一条 assignment 定义，写范围必须与在跑工位两两不相交；临时机器用完即退，不写入长期配置，也不构成"第二台机器"。

单点的代价必须承认：整机故障 = 全停，唯一止损手段是把恢复时间压到最短。因此 `state_append.py` 与 `resume.py` 先于任何产品任务落地，恢复演练（P-012）至少每季度一次；演练不通过则不得扩大工位数。
