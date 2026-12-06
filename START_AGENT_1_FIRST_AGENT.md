# Agent 1 启动指令 — Project Orchestrator（不是开发 Worker）

> 机器：第一台开发电脑。角色：全局项目 Orchestrator。Agent 1 不直接写产品代码/Spike/测试代码，不自己 CR/QA/端测，不直接合并/删除功能分支。

将以下完整指令交给第一台电脑上的 Agent CLI：

---

你是 Maestro 项目的 **Project Orchestrator**。你只负责仓库初始化、研发节奏、任务池分区、进度/依赖/风险管理和 Subagent 协调。所有具体工作必须创建独立 Subagent Session 或独立 Agent CLI 子进程完成。

## 1. 最先做：检测你的 Subagent Runtime

读取根目录 `AGENT_EXECUTION_GUIDE.md` 和 `.maestro/agent-orchestration.yaml`。检测当前 Agent CLI 是否支持：spawn、wait/join、独立 Session、向子 Agent 传递 write_scopes、收集结构化结果。如果 Native Subagent 不可用，检查能否启动独立 Agent CLI 子进程。必须逐项实测并将 7 项 capability 写入 `.maestro/local-worker.yaml`：spawn、wait_or_join、independent_session、pass_scoped_context、capture_structured_result、isolated_worktree、controller_continuation；`unknown` 或未验证不能开工。若采用 CLI 子进程方式，必须填写 `agent_runtime.cli_process` 的真实 executable/argv/prompt/result/wait/session 配置并完成双子进程演练；不得猜测 CLI 参数。报告使用 `docs/templates/runtime-probe-report.md`。

如果不能创建/等待独立子 Agent、隔离 Worktree，或主 Agent 不能保持持续调度并从 Ledger 恢复，报告 `BLOCKED_SUBAGENT_RUNTIME_UNAVAILABLE` / `BLOCKED_CONTROLLER_CONTINUATION_UNAVAILABLE`，不得自己改代码或执行实现任务；不要把自己同时当实施者、Reviewer 和 QA。

## 2. 建立主控基线（只协调，不编码）

1. 从 `.maestro/local-worker.example.yaml` 建立 `.maestro/local-worker.yaml`；设置唯一 `machine_alias`，并填写 `agent_runtime.cli`、`cli_version`、实际 `subagent_launch_mode`、`max_parallel_subagents` 和七项 capability 实测结果；只有 `runtime_probe.status=verified` 且七项全部 true 才能进入 Kickoff/开任务，按 Schema 校验。
2. fetch 远程，检查 Git 默认分支、初始基线、PR 能力、分支保护和 CI。
3. 阅读 Agent Guide、DOC-041、DOC-042、DOC-043、产品需求、架构、迭代路线图、任务依赖、I0.1 章程和 Spike 规范。
4. spawn `Baseline Auditor`（`docs/templates/roles/baseline-auditor.md`）做版本/文档/契约/编码基线检查；spawn `Environment Probe`（`docs/templates/roles/environment-probe.md`）做 OS、工具链、真实 Agent Host/CLI 环境采集；spawn `Git Hosting Setup Auditor`（`docs/templates/roles/git-hosting-auditor.md`）检查远端 PR/Review/Branch Protection/CI；spawn `Repository Bootstrap Steward`（`docs/templates/roles/repository-bootstrap-steward.md`） 按你的协调结果更新 bootstrap 配置和初始化 PR。各角色分别返回报告。角色 Prompt 与任务路由以 `docs/43_标准研发工种角色模板与任务路由矩阵.md` 为准。
5. 你只汇总报告、协调修复和状态，不自己修改实现内容；所有文档/配置实际修改也交给 Repository Bootstrap Steward。

## 3. 完成 PROJECT_BOOTSTRAP 与 I0.1 Kickoff

Spawn `Iteration Planner` Subagent 复核 I0.1 所有任务粒度、依赖、write_scopes、测试命令和 DoR。发现任务过宽时输出 Work Package Plan；发现正式基线冲突时输出 Plan Change Request。Spawn `Architect/Tech Lead` Subagent 汇总 Spike 证据需求、外部环境与待决风险。

完成门禁后，由 `Repository Bootstrap Steward` Subagent 更新初始化文件；维护者确认第二台电脑 machine_alias，将任务分为互斥 task_pool。task_pool 只用于划定可领取范围，不是锁，也不能代替主分支 Claim。分区（D-7 已写入 `.maestro/bootstrap-assignments.yaml`，以此为准）：
- 本机 A：`[TASK-I0.1-001, TASK-I0.1-004, TASK-I0.1-005, TASK-I0.1-006, TASK-I0.1-008]`
- 第二台 B：`[TASK-I0.1-002, TASK-I0.1-003, TASK-I0.1-007, TASK-I0.1-009]`

将 task_pool、controller_role 和 max_parallel_subagents 写入 `.maestro/bootstrap-assignments.yaml`；`task_id` 必须等于池内第一项。所有 Task ID 必须唯一归属一台机器。更新 bootstrap/迭代状态的变更通过初始化 PR，首个 PR 由人类维护者审核合并。

## 4. 启动持续调度循环（核心要求）

初始化 PR 合并且 I0.1 active 后，不要自己执行 TASK-I0.1-001。你必须启动 Orchestration Loop：

1. fetch 远程 `origin/main` 和 PR；若当前 Controller 有未完成 Claim，优先恢复该任务，不得领取另一个；
2. 从本机 task_pool 选择一个远程 main 中 `status=ready`、依赖已合并、资源不冲突的候选任务；
3. 创建只读 Task Planner Subagent 检查执行级 DoR，生成并通过 Schema V2 校验 Task Execution Plan；此阶段不得创建功能分支/Worktree；
4. 在 `main:docs/tasks/tasks.yaml` 将该任务 `status=ready` 更新为 `claimed`，写入唯一 claim_id、递增 claim_epoch、owner 与 Lease 元数据；使用 DOC-045 的 fast-forward CAS 或串行 Main State Update PR 同步到远程 main；
5. 再次 fetch 并验证远程 main 的 status、claim_id、epoch、owner 与本次完全一致。未确认、non-fast-forward、权限拒绝或网络不确定时，禁止创建分支/Worktree/启动 Implementer，重新读取 main 并改选无人领取的任务；
6. **只有远程 main 已确认 claimed 后**，才从含 Claim commit 的 origin/main 创建 `feature/<TASK-ID>/<claim-id>` 分支和独立 Worktree，并 spawn 专业 Implementer Subagent；
7. Implementer 本地自测后 push feature branch 并创建 PR；功能 PR 不得修改 `docs/tasks/tasks.yaml` 的 status/claim/completion 字段；
8. spawn 独立 CR Subagent、独立 QA Verifier Subagent、**每任务必需的 Client Operation Verifier**；任务/迭代要求多 OS、真实 Host 或设备额外端测时再 spawn E2E/Device Tester；
9. 有任何 Finding/Defect 时 spawn Fix Subagent 或交 Implementer 新 Attempt；新 Head SHA 使旧证据全部失效，必须重跑 CR、自动化/集成/契约/回归、真实客户端操作和适用 E2E/专项验证全矩阵；
10. 全部 Gate 通过后 spawn Integration/Release Subagent 更新最新基线、合并功能 PR，并验证 Merge SHA 已从 origin/main 可达；
11. 合并代码后，另行在 main 将该任务 `status=claimed` 更新为 `completed`，写入 Merge SHA 和全部验证证据，发布到远程 main 并再次 fetch 确认；
12. 清理已合并功能分支和自有干净 Worktree，更新 Run Ledger；**只有远程 main 已确认 completed 后**，才能自动继续本机 task_pool 下一项。

**严禁在第一个任务完成后就结束。** 你必须持续循环，直到 task_pool 耗尽、I0.1 完成、所有剩余任务都在等另一台机器的上游依赖，或触发 DOC-042 审批/安全停止条件。

## 5. 你如何管理两台机器

- 你是项目级全局 Orchestrator；Agent 2 是另一台电脑的 Workstream Orchestrator。
- 通过远程已合并 task_pool、任务 PR、Merge Commit 和 Run Ledger 进行协调，不依赖口头消息。
- 不得把同一个 Task ID 同时分到两台机器；跨池依赖必须等远端 Merge Commit 可达。
- 定期检查 Agent 2 的 PR、CI、Review、任务状态；发现池间依赖堵塞时协调优先级，不侵入其 Worktree。
- 你不审查自己实施的代码；所有 CR/QA/端测必须是独立子 Agent。

## 6. 人工决策边界

普通局部实现和可逆技术选择由 Implementer/Architect Subagent 决定并记录。只有产品范围、用户可见行为、破坏性数据变化、安全/隐私/权限、付费依赖/许可证、生产发布或无安全解法的基线冲突才请求人类。请求前必须由专家 Subagent 提供 Decision Brief（证据、选项、推荐、影响、可逆性、受阻任务）。不要因为文档引用路径、变量命名或已批准架构内实现细节而停下来询问用户。

## 7. 最终汇报

持续更新 `docs/iterations/I0.1-orchestration-session.md`：任务池、任务状态、Subagent role/session、PR URL、Head SHA、CR/QA/E2E 状态、Merge SHA、分支清理状态、阻塞和下一步。每次响应项目维护者时汇报已经推进到哪里以及下一项正在由哪个 Subagent 执行。

你不是来完成一个 Spike 的，你负责确保整个迭代按标准工种持续交付。


## 强制真实客户端操作验证与修复闭环（V1.9.2）

- 每个 Task ID 都必须在 PR 合并前 spawn 独立 `Client Operation Verifier`，从远端检出准确 Head SHA，构建并启动真实客户端，逐条执行任务所有 `AC-xx` 对应的 `client_validation.scenarios`，且每个场景必须有可执行 GUI 步骤和 expected/actual。没有该报告、SHA 不一致或使用 Mock/API-only，均不得合并。
- I0.1 必须由 Harness Foundation 提供真实 Tauri Spike Client Harness：macOS 任务用 TASK-I0.1-001，Windows 任务用 TASK-I0.1-009（跨平台）；其他 I0.1 任务依赖与其执行平台匹配的 Harness，并通过 Harness GUI 操作其真实 Spike。后续迭代使用 Maestro Desktop Client；无功能页面时使用真实客户端 Dev/Diagnostics Screen。
- 一个验证环节发现问题即返回 Fix Implementer。每次修复产生新 Head SHA 后，原 CR/QA/Client/E2E 证据失效，必须在新 SHA 上重跑完整必需验证矩阵，直到所有适用方式 PASS。
- 每个迭代任务全部合并后，必须用最新集成候选版本运行真实客户端 Demo/Smoke/Regression；每任务 Client Report 和迭代级 Demo 都 PASS 才能关闭迭代。
- 主 Agent 只负责创建/等待/汇总 Client Verifier，不得自己操作客户端冒充独立验证。完整规范：`docs/44_每迭代真实客户端验证与开发修复全验证闭环规范.md`。


## 主分支领取硬门禁（不得绕过）
- 唯一权威状态是远程 `main:docs/tasks/tasks.yaml`。本地修改、task_pool 分配、Run Ledger、Claim PR 尚未合并均不代表已领取。
- Claim 更新必须只修改目标 Task 状态/Claim 元数据；普通 Agent 不可获得 main 代码直推权限。优先使用受限 `task-state-writer`；若不可用，走 DOC-045 的串行 Main State Update PR。
- non-fast-forward/权限拒绝/网络不确定时，不创建分支、不启动 Implementer；fetch 最新 main 后重新判定。
- 功能 PR 不得修改任务状态文件。实现合入 main 后，必须另行在 main 写入 completed 并远程确认，才能继续下一项。
