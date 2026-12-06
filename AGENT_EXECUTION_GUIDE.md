# AGENT_EXECUTION_GUIDE.md — Maestro 唯一研发执行入口

**文档版本：** V1.10.0  
**适用对象：** Agent 1 / Agent 2 主 Agent Orchestrator、所有 Subagent、人工 Reviewer  
**权威原则：** 远程默认分支最新已合并 Commit 是公共研发基线；主 Agent 只负责协调，具体工作必须委派给 Subagent。

## 0. 项目阶段顺序

`PROJECT_BOOTSTRAP → I0.1 → I1.1 → I1.2 → I1.3 → I1.4 → I1.5 → I1.6 → I1.7 → I1.8 → V1.0 Release Gate → I1.9 → I2.0`

I0.1 是新项目第一个产品研发迭代；I2.0 是 V1.0 之后增强阶段。文档版本号不是产品迭代号。

## 1. 最重要的角色规则：主 Agent 是 Orchestrator，不是 Worker

Agent 1 和 Agent 2 都必须以主 Agent Orchestrator 身份运行：
- Agent 1：`project_orchestrator`，负责项目初始化、Kickoff、全局进度、task_pool 分区和跨机器协调。
- Agent 2：`workstream_orchestrator`，负责第二台机器 task_pool 中的任务编排和持续推进。
- 两个主 Agent 均不得直接实现产品代码/Spike/测试代码，不得亲自充当自己 Implementer 的独立 CR/QA/E2E，不得自行合并或清理分支。
- 需求细化、架构、实现、Code Review、QA、E2E/端测、集成/合并/分支清理必须创建独立 Subagent Session 或独立 Agent CLI 子进程执行。

权威详细规则：`docs/41_主Agent持续调度与Subagent编排规范.md`；决策/任务细化规则：`docs/42_任务细化决策分级与人类审批边界.md`；角色/流水线路由：`docs/43_标准研发工种角色模板与任务路由矩阵.md`；机器配置：`.maestro/agent-orchestration.yaml`。

### 1.1 开始前必须检测 Subagent Runtime

检测当前 CLI 是否具备 `spawn`、`wait/join`、独立 Session、传递受限上下文、收集结构化结果、独立 Worktree 和 `controller_continuation`（子 Agent 返回后主控循环继续）的能力。将每一项实测值写入本机 `.maestro/local-worker.yaml`，auto-detect/unknown 不算 PASS。优先 Native Subagent；不支持时可启动独立 Agent CLI 子进程，但必须按 `.maestro/local-worker.yaml` 的 `cli_process` 写入该 CLI 实测的 executable/argv/prompt/result/wait/session 参数，并完成双子进程演练，不得猜测命令行参数。探测报告模板见 `docs/templates/runtime-probe-report.md`。

如果二者都不支持 Spawn/Join/独立 Session/独立 Worktree，或无法保持主控持续循环/从 Run Ledger 恢复：报告 `BLOCKED_SUBAGENT_RUNTIME_UNAVAILABLE` 或 `BLOCKED_CONTROLLER_CONTINUATION_UNAVAILABLE`，不得由主 Agent 自己代做实现、CR、QA 或端测。可以继续只读调查并给出需要切换的 Runtime 能力，不得假称满足本流程。

## 2. 全新仓库启动门禁

PROJECT_BOOTSTRAP 至少完成：远程仓库和默认分支；基线测试；README/MANIFEST/CHANGELOG/Agent Guide 版本一致；两台电脑不同 machine_alias；Git 保护策略/临时人工审核规则；首发 OS 和真实 Agent Host 条件；I0.1 Kickoff/DoR；互斥 task_pool 分配。

- `readiness=ready` 只表示任务卡的机器可读契约完整。
- `status=ready` 且当前迭代 active、依赖 Merge Commit 可达、机器 assignment/task_pool 有效，只代表可申请 Claim；最终领取成功必须在远程 `origin/main:docs/tasks/tasks.yaml` 中确认 `status=claimed`、本次 `claim_id/epoch/owner` 完全匹配。
- Agent 2 必须等 Agent 1 的 PROJECT_BOOTSTRAP PR 合并并取得远程 task_pool assignment 后加入。

## 3. task_pool：持续执行，不再是单任务 Worker

`.maestro/bootstrap-assignments.yaml` 每台电脑一条 assignment，包含：
- `machine_alias`：本机 `.maestro/local-worker.yaml` 中的唯一稳定别名；
- `task_id`：兼容字段，必须等于 `task_pool[0]`；
- `task_pool[]`：本机主 Agent 被授权持续调度的多个 Task ID；
- `controller_role`：`project_orchestrator` 或 `workstream_orchestrator`；
- `max_parallel_subagents`：并发子 Agent 上限。

每个 Task ID 只能属于一个机器 task_pool。主 Agent 不能领取池外任务。task_pool 只提供授权范围，不等于 Claim。池内任务只有在 active iteration、远程 main 中 status=ready、readiness=ready、全部依赖已合并、测试环境和写范围满足后才可申请领取。任务领取只能在 main 的 `docs/tasks/tasks.yaml` 把 status 更新为 `claimed`，推送/合并至远程 main 并再次 fetch 确认后才算成功。确认之前严禁创建功能分支、Worktree 或启动 Implementer。每个父 Task 同时只允许一个活动 Implementer Worktree；每个 Controller 同时最多一个未完成父任务。

## 4. 强制持续调度循环（Claim/Completion 双主分支门禁）

主 Agent 必须反复执行，直到 task_pool 耗尽、迭代通过、剩余任务全部依赖阻塞或触发明确人类审批/安全停机。一个 Controller 同时最多只能有一个未完成父任务：已有 Claim 时必须恢复原任务，不得领取下一项。**不得在第一个任务结束后退出**；必须在远程 main 确认 completed 后继续调度下一项。

1. `git fetch --prune origin`，同步 `origin/main`，从远程任务状态、PR、CI 和 Run Ledger 恢复现场。
2. 重建本机 task_pool 候选队列。只筛选远程 main 中 `status=ready`、`readiness=ready`、迭代 active、依赖 Merge Commit 可达、DoR/测试环境/write scopes 满足的任务；task_pool 仅是授权范围，不是锁。
3. 派只读 Planner Subagent 完成任务细化、执行计划、Write Scope 和六类验证矩阵；Planner 阶段不得创建功能分支、Worktree 或启动 Implementer。
4. 在 `main:docs/tasks/tasks.yaml` 将选中任务由 `status=ready` 更新为 `status=claimed`，生成唯一 `claim_id`、递增 `claim_epoch`，写入 owner、Lease、Base SHA 和 Task Spec SHA。提交必须仅包含目标 Task 合法状态/Claim 字段变更。
5. 使用受限 task-state-writer 的 main fast-forward CAS，或 DOC-045 定义的串行 Main State Update PR，将 Claim 状态真正同步到远程 main。
6. 再次 fetch `origin/main`，确认目标任务 `status=claimed` 且 `claim_id/epoch/owner` 完全匹配、Claim commit 可达。non-fast-forward/权限拒绝/网络不确定/远程不可达时，禁止创建分支/Worktree/启动 Implementer；先 fetch 并重新判定。
7. **仅当远程 main 的 Claim 已确认，才允许**从包含 Claim commit 的 `origin/main` 创建 `feature/<TASK-ID>/<claim-id>` 分支与隔离 Worktree，并启动 Implementer Subagent。
8. Implementer 实现、自测、push Feature Branch、开 PR；功能 PR 禁止修改 `docs/tasks/tasks.yaml` 的 `status`、`claim`、`completion` 字段。随后由独立 CR、QA、每任务必需 Client Operation Verifier 和适用 E2E Subagent 对同一 Head SHA 验证；修复后对新 Head SHA 重跑完整必需矩阵。
9. 所有 Gate 通过后由 Integration/Release Subagent 通过受保护分支/Merge Queue 合并功能 PR；fetch 并验证 Merge SHA 已从 `origin/main` 可达。
10. 在最新 `main:docs/tasks/tasks.yaml` 单独将该任务由 `claimed` 更新为 `completed`，写入 PR URL、Merge SHA、已验证 Head SHA、完成时间和证据引用；按 main CAS/串行 Main State Update PR 同步远程，并再次 fetch 确认 completed 状态及元数据完全匹配。
11. 清理已合并远程 Feature Branch、自身创建且干净的 Worktree/本地分支，更新 Run Ledger。**只有远程 main 已确认 `status=completed` 后，当前 Controller 才允许领取下一项任务**，然后返回第 1 步。

如果 Claim 已成功但执行中断，重启后必须先恢复对应 Claim 和 Worktree/PR 状态；不能新领任务。Lease 超时不自动释放，接管按 DOC-045 做维护者批准、epoch 递增和旧 Worker fencing。

允许停止条件以 DOC-041 第 4.1 节为准。任务代码合并、子 Agent 返回、PR 关闭或当前对话结束均不单独构成停止或领取下一任务的条件。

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

所有 Subagent 使用 `docs/templates/subagent-task.md` 接收任务、选择且仅选择一个 `docs/templates/roles/*.md` 角色模板，用 `docs/templates/subagent-result.md` 回报结果。父任务拆分使用 `docs/templates/task-execution-plan.yaml`。

## 6. 分支与 PR 生命周期

分支命名：`feature/<TASK-ID>/<claim-id>`，且只能在远程 main 已确认该 Claim 后创建。任务流程必须是：

`独立 Implementer → 本地自测 → push 远端 → PR → 独立 CR + QA + 每任务真实客户端 GUI 验证 + 适用 E2E/专项 → Finding → Fix → 新 SHA 全量必需验证重跑 → Integration Subagent 合并 → 验证 Merge SHA → main 更新并远程确认 `completed` → 删除远端分支 → 清理自有 Worktree → 才允许下一次 Claim`

合并门禁：Review/CI/QA/每任务真实客户端操作/适用 E2E 全部通过；同时检查远程 main 中当前 Claim ID/Epoch、PR 未改任务状态文件；Reviewer/QA 绑定当前 PR Head SHA；PR 基于最新默认分支；没有阻塞 Finding/Defect；Completion Evidence 齐全。Head SHA 改变后，全部旧证据失效，必须重跑完整必需验证矩阵，不得只重跑失败项。远端分支删除失败要报告 `cleanup_pending`，不能虚报完成。禁止 force push、删除未合并分支或清理未知 Worktree。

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
- 领取和完成状态只能存在于 `main:docs/tasks/tasks.yaml`；独立 `maestro-control` 引用不再是权威状态源。受保护 main 不能直接状态写入时，使用串行 Main State Update PR；只有该 PR 合入 main 并远程确认才算成功。
- 功能 PR 禁止修改 `docs/tasks/tasks.yaml` 状态/Claim/Completion 字段；完成任务必须在实现 PR 合并后单独写入 main `status=completed` 并远程确认。
- 不允许 `git reset --hard`、`git clean -fdx`、`git push --force`，不清理不明改动。
- 下游任务依赖只有在上游 Merge Commit 可从远程默认分支到达后才算完成。

## 9. 每轮必须保留的进度记录

更新 `docs/iterations/<ITERATION>-orchestration-session.md`（首次可从 `docs/templates/iteration-orchestration-ledger.md` 复制），至少包括：task_pool、任务状态、子 Agent role/session、branch、PR URL、Head SHA、Review/QA/E2E 结果、Merge SHA、Cleanup、Blocker、下一步和交接。禁止记录私有思维链、系统提示、密钥或完整环境变量。

主 Agent 重启时必须由 Git/PR/CI/Run Ledger 重建状态；不得依赖旧聊天会话。

## 10. 文档/代码开工检查

以下基线校验也必须由独立 `Baseline Validation Subagent` 执行；主 Agent 只收集报告，不把自己充当独立验证者。

开始前执行：

```bash
python tests/test_task_readiness.py
python tests/test_document_contracts.py
python tests/test_doc_encoding.py
python tests/test_i2_contracts.py
python tests/test_project_launch_gates.py
python tests/test_agent_orchestration_contracts.py
```

任务变更还必须执行任务卡自身 `test_commands`、相关 migration/schema、集成和 E2E 测试。每条命令必须记录退出码，未执行不填 PASS。

## 11. I0.1 当前机器分池建议

以下分区已由维护者在 D-7/D-14（2026-12-05）批准并写入 `.maestro/bootstrap-assignments.yaml`，本节必须与该文件一致：
- Agent 1 / A：`TASK-I0.1-001, 004, 005, 006, 008`
- Agent 2 / B：`TASK-I0.1-002, 003, 007, 009`

该分区让桌面、ACP/Session、并发与结论签署归 A；IPC、CLI 安装、Worktree/权限与跨平台 Harness 归 B；所有依赖按远程 Merge Commit 解锁。task_pool 的任何变更仍须经 DoR/维护者批准后写入该文件，不由 Agent 自行改写。I0.1 任务输出仅放 `docs/spikes/i0.1/<TASK-ID>/`。

## 12. 最终原则

主 Agent 是调度者，不是万能 Worker。子 Agent 是具体工种执行者；PR 和 Git Merge 是协作事实来源；自动持续推进优先于频繁向用户提问；涉及用户意图、正式基线、安全、隐私和不可逆风险时才请求人类审批。任何无法满足 Subagent 独立性或 Git 证据门禁的流程必须明确 Blocked，不得伪造通过。



## 13. V1.9.2 每条验收标准的真实客户端验证与全量修复闭环

- 每张任务卡必须包含结构化 `AC-xx` 验收项；每条 AC 至少映射一个独立 Client Scenario。不得把多条 AC 合并成“整体可用”一个场景。
- Planner 在实现前必须输出 Task Execution Plan Schema V2，并填写六类完整 `verification_matrix`（CR、自动化、集成/契约/回归、真实客户端、适用 E2E/OS/Host、安全/性能/可访问性）；每项必须写 required/not_applicable、角色、理由和证据要求。真实客户端永远 required，not_applicable 必须有开发前理由。
- Planner 必须把每条 AC 场景细化为 `scenario_mode`、`preconditions`、`ui_steps`、`expected_result`、`failure_or_recovery`、`cleanup_steps`；Schema 强制校验。
- 每任务在 PR 合并前由独立 Client Operation Verifier 从准确 Head SHA 构建并启动真实客户端，逐条完成 GUI 操作。I0.1 使用与执行平台匹配的真实 Tauri Harness（macOS 任务用 TASK-I0.1-001；Windows 任务用 TASK-I0.1-009 跨平台 Harness）；I1.1 以后使用 Maestro Desktop Client；后台任务通过真实客户端 Dev/Diagnostics Screen 调用实际变更路径。
- CR、自动化、集成/契约/回归、真实客户端操作和适用专项任一失败即 Fix；每次修复产生新 SHA，全部旧证据失效，完整必需验证矩阵全量重跑，直到全 PASS。
- 每迭代退出前使用最新集成候选真实运行客户端完成核心流程 Demo/Smoke/Regression；有问题则 Fix、新候选、全量验证和 Demo 循环。缺证据/未运行真实客户端不得关闭迭代。详见 DOC-044。
