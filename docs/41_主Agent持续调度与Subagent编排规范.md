# DOC-041 主 Agent 持续调度与 Subagent 编排规范

| 属性 | 值 |
|---|---|
| 文档 ID | DOC-041 |
| 版本 | 1.2.0 |
| 状态 | Engineering Baseline |
| 适用对象 | 项目主 Agent、工作流主 Agent、Subagent、项目维护者 |
| 权威配置 | `.maestro/agent-orchestration.yaml` |
| 关联 | DOC-025、DOC-026、DOC-029、DOC-030、DOC-042、DOC-043、DOC-044、DOC-045 |

## 1. 目的与本次纠正

本规范修正旧执行模式的四个缺陷：每台机器的 Agent 只领取一个任务便停止；任务执行时缺少细化和专业角色协作；缺少“推送功能分支→独立 CR/QA/端测→合并→删除分支”的流水线；把主 Agent 当作直接写代码的 Worker，而不是进度负责人和 Subagent 调度器。

Maestro 研发采用 **Orchestrator + Subagent Team** 模式。主 Agent 不承担具体实现、独立代码审查、验收测试、端到端测试或合并清理；这些具体工作必须委派给职责分离的 Subagent。主 Agent 只管理目标、计划、队列、依赖、角色分配、进度、风险和人工决策入口。

本规范同时适用于两台电脑：每台电脑可以运行一个主 Agent Orchestrator；两台主 Agent 通过 Git 共享的 task pool 分区协作。主 Agent 内部的 Subagent 是本机运行的独立 Agent Session/进程，不能被误认为跨机器的全局锁。

## 2. 角色拓扑

### 2.1 主 Agent：Project / Workstream Orchestrator

职责：
- 读取已合并的计划、任务池、任务状态、依赖、PR 和 CI 状态；
- 选择下一个 Ready 且属于本机 task_pool 的任务；
- 为每个父任务启动 Task Planner Subagent；
- 根据执行计划创建并监督角色匹配的子 Agent；
- 协调任务依赖、并行度、资源冲突、跨机器交接和阻塞；
- 汇总专家建议，作出授权范围内的低风险可逆决策；
- 维护进度台账并在任务合并后继续下一项；
- 只有触发 DOC-042 的人类审批门禁时才请求用户拍板。

禁止：
- 直接实现产品代码、Spike 代码或测试代码；
- 亲自充当自己所调度 Implementer 的 Code Reviewer、QA 或端测员；
- 亲自执行应由验证角色承担的验收测试并将其报告为独立验证；
- 绕过 Integration/Release Subagent 直接合并或删除分支；
- 在一个任务 Done 后自动结束整个 Agent 会话，除非任务池耗尽、迭代退出或达到明确阻塞条件。

主 Agent 可做只读 Git/PR/CI 查询、任务队列编排、Session 生命周期管理和协调记录，不得把只读检查扩大为实现工作。

### 2.2 必需 Subagent 工种

| Subagent 工种 | 主要职责 | 主要交付物 | 与其他角色的隔离要求 |
|---|---|---|---|
| Repository Bootstrap / Plan Steward | 仓库元数据、启动配置、迭代计划、task_pool 和 Run Ledger 的受限更新 | Bootstrap PR、Plan Revision、任务池配置 | 不实现产品功能；所有修改走 PR |
| Task Planner / BA | 核对任务规格、细化工作包、识别未决问题、补全测试路径 | Task Execution Plan、CR 草案、风险列表 | 不直接写实现代码 |
| Product Analyst / Product Lead | 需求/用户故事/验收有歧义时核对 PRD，整理跨角色评审和产品决策 | PRD/Review 建议、Decision Brief | 不擅自修改批准基线；范围变更需审批 |
| Domain Analyst / Architect | 领域规则、状态机、模块边界、技术方案、ADR/Plan Change 建议 | Domain Note、Architecture Note、ADR/CR 草案 | 不代替用户批准范围或破坏性变化 |
| Frontend / Backend / Desktop / Daemon / Adapter Implementer | 按工作包专业方向实现代码、Spike、测试辅助代码和实现文档 | Commit、Implementation Report、自测结果 | 只写分配的 Worktree/Scope |
| Code Reviewer（CR） | 对远端 PR 的精确 Head SHA 做独立审查 | Review Report、Finding 列表 | 必须不是该 Head 的作者；只读，不私自改实现 |
| QA Verifier | 执行单元、集成、契约、回归测试并核验验收标准 | QA Report、Defect | 与 Implementer Session 独立 |
| Client Operation Verifier | 每个任务必做的真实 Maestro Client GUI 操作验证 | Client Operation Report、逐场景结果、截图/录屏/脱敏日志 | 每任务必须执行；与 Implementer Session 独立；Mock/API-only 不能替代 |
| E2E / Device Tester | 额外的多 OS、安装包、操作系统/设备端测、真实 Host 和跨设备流程 | E2E Report、录屏/日志/环境证据 | 按任务/迭代要求执行；不能用 Mock 冒充实机；不替代 Client Operation Verifier |
| Integration / Release Engineer | 更新基线、处理合并策略、执行 Merge Gate、合并和清理分支 | Merge Report、Merge SHA、Cleanup Report | 不审查自己写的实现；合并前必须读取独立审查证据 |

同一个 Host 可使用不同子 Agent Session、不同 Agent 实例或不同 CLI 子进程实现这些工种；身份隔离的关键是独立 Session、独立上下文与权限边界，而不是模型名称不同。Implementer、CR、QA、Client Operation Verifier、E2E 必须至少是不同的 Agent Session。涉及高风险安全改动时，CR 还应使用独立 Agent Runtime 或人类 Reviewer。

### 2.3 两台电脑的主 Agent 分工

- Agent 1：`project_orchestrator`，负责 PROJECT_BOOTSTRAP、迭代 Kickoff、全局进度、任务池分区、I0.1 汇总和跨机协调。不得自己实现 Spike。
- Agent 2：`workstream_orchestrator`，负责其远程 task_pool 内任务的子 Agent 编排、PR/验证状态同步和结果回报。不得只作为一次性单任务 Worker。
- 两者均不得领取对方 task_pool 中的任务。跨池依赖通过 Git Merge Commit 和公开报告接力，不靠聊天口头通知。

## 3. Subagent Runtime 能力门禁

主 Agent 在首次启动必须检测当前 Agent Host/CLI 是否具备，并将检测模式写入本机 `.maestro/local-worker.yaml` 的 `agent_runtime`（该文件由 Git 忽略）：
1. `spawn`：创建新的 Subagent 或独立 CLI 子进程；
2. `wait/join`：等待子 Agent 完成并收集结果；
3. 独立 Session / 独立上下文；
4. 向子 Agent 传递任务范围、文件写入范围、基线 SHA 和验收标准；
5. 收集结构化结果、退出码、日志和失败原因；
6. 对并发子 Agent 配置独立 Worktree，避免共用同一可写目录。
7. `controller_continuation`：子 Agent 返回、PR 合并或主控上下文 checkpoint 后，Orchestrator 能继续调度下一工作包；不能只在一个任务完成后结束当前会话。

优先使用 Host 的 Native Subagent 能力；不具备时可以启动多个独立 Agent CLI 进程。选择 CLI 进程模式时，必须在本机 `.maestro/local-worker.yaml` 的 `agent_runtime.cli_process` 填写从该 CLI 官方帮助/实测得到的 `executable`、`argv_template`、`prompt_transport`、`result_transport`、`wait_strategy` 和 `session_id_capture`，并以最小双子进程演练确认 `verified=true`；不得猜测不同 CLI 的参数或只写一个可执行文件名。若 CLI 进程也无法创建/等待，或 Runtime 无法维持 controller loop 并从 Run Ledger 恢复，必须分别标记 `BLOCKED_SUBAGENT_RUNTIME_UNAVAILABLE` / `BLOCKED_CONTROLLER_CONTINUATION_UNAVAILABLE`，不得由主 Agent 自己代做实现/审查/测试来伪装符合要求。此时允许输出运行时缺口、所需工具能力和可替换 Host 建议，但不得继续具体代码任务。

任务执行计划使用 `.maestro/schemas/task-execution-plan.schema.json` 校验；Subagent 结果使用 `.maestro/schemas/subagent-result.schema.json` 校验。每台电脑先复制 `.maestro/local-worker.example.yaml`，再实测并填写 `spawn`、`wait_or_join`、`independent_session`、`pass_scoped_context`、`capture_structured_result`、`isolated_worktree`、`controller_continuation` 七项能力；任一值为 `unknown/false` 或 `runtime_probe.status != verified`，不得开放该机 task_pool。`auto-detect` 只是探测前状态，不是能力证明。仓库实际任务应按 `owner_role` / `area` 映射到 Frontend、Backend、Desktop、Daemon、Adapter、Security 等专业 Implementer，不得将所有任务不加判断地交给泛化“Coder”。Git Hosting 如果缺少创建 PR、读取 CI、合并或删除分支的权限，应把对应流水线阶段置为 `BLOCKED` 并报告缺少权限；不得用本地 Commit 代替远端 PR/合并。

所有 Subagent 启动记录至少包含 `run_id`、`parent_task_id`、`work_package_id`、`role`、`agent_runtime`、`session_id`、`base_sha`、`branch`、`write_scopes`、`input_refs`、`acceptance_criteria`、`started_at`。完成记录必须包含 `status`、`head_sha`（如有）、`changed_files`、`commands_and_exit_codes`、`evidence_refs`、`known_issues`、`handoff_summary`。

## 4. 持续执行循环（不可只做一个任务）

主 Agent 必须运行以下调度循环：

```text
SYNC REMOTE MAIN
  ↓
REBUILD QUEUE FROM TASK POOL + MAIN TASK STATUS + MERGED DEPENDENCIES + OPEN PRS
  ↓
IF THIS CONTROLLER HAS AN UNCOMPLETED CLAIM: RESUME THAT TASK; DO NOT CLAIM ANOTHER
  ↓
SELECT ONE UNCLAIMED TASK (remote main status=ready)
  ↓
SPAWN TASK PLANNER SUBAGENT (READ-ONLY PLAN; NO FEATURE BRANCH/WORKTREE)
  ↓
REVIEW EXECUTION PLAN / RESOLVE SPEC GAPS
  ↓
ATOMICALLY UPDATE docs/tasks/tasks.yaml ON MAIN: ready → claimed + claim_id/epoch/owner
  ↓
PUBLISH CLAIM TO REMOTE MAIN (CAS OR SERIAL MAIN STATE UPDATE PR)
  ↓
FETCH AND VERIFY REMOTE MAIN CLAIM EXACTLY MATCHES; IF NOT, ABORT CLAIM AND RESELECT
  ↓
ONLY NOW CREATE FEATURE BRANCH/WORKTREE AND SPAWN IMPLEMENTER SUBAGENT(S)
  ↓
PUSH FEATURE BRANCH + OPEN IMPLEMENTATION PR (PR MUST NOT CHANGE TASK STATUS FIELDS)
  ↓
SPAWN CODE REVIEW + QA + MANDATORY REAL CLIENT OPERATION + REQUIRED E2E SUBAGENTS ON SAME HEAD SHA
  ↓
IF ANY FINDING: FIX → NEW HEAD SHA → INVALIDATE PRIOR VERIFICATION → RE-RUN THE FULL REQUIRED VERIFICATION MATRIX
  ↓
SPAWN INTEGRATION/RELEASE SUBAGENT
  ↓
MERGE IMPLEMENTATION PR → VERIFY MERGE SHA IS REACHABLE FROM REMOTE MAIN
  ↓
ON MAIN: UPDATE TASK claimed → completed + MERGE SHA + EVIDENCE; PUBLISH AND VERIFY REMOTELY
  ↓
CLEAN UP MERGED FEATURE BRANCH/OWNED WORKTREE; UPDATE RUN LEDGER
  ↓
ONLY AFTER REMOTE MAIN CONFIRMS completed: CONTINUE TO NEXT TASK (RETURN TO SYNC)
```

执行要求：
- 一个任务完成后必须先在远程 `main:docs/tasks/tasks.yaml` 确认 `status=completed`，再重新 fetch 并重建队列；不得等待用户再次说“继续”，也不得在此之前 Claim 下一项。
- Claim 必须在 main 上完成并远程确认后才能创建功能分支/Worktree。Claim push 非 fast-forward、权限拒绝或网络结果不确定时，禁止启动 Implementer；fetch 并重新判定。
- 同一 Controller 同一时间最多一个未完成 Claim；不同 Controller 可以领取不同 Ready Task。功能分支禁止修改 `docs/tasks/tasks.yaml` 的 status/claim/completion 字段。
- 一个父任务可能包含多个 Work Package；在写范围、资源和依赖互不冲突时可并行，否则串行。
- 每台主 Agent 在自己的 `task_pool` 内持续调度，不能因为 `task_id` 字段只指向首项就误以为池中只有一个任务。
- 若暂时没有 Ready 任务，检查是否有上游 PR、CI、Review、E2E 或另一台机器任务正在推进；可等待并轮询已有子 Agent/PR 状态。不得无意义地反复空转；达到 `max_no_progress_cycles` 后写明精确阻塞原因。
- 主 Agent 会话重启后，从远程任务状态、PR/MR、Commit、CI 和任务池重建状态；不能假定旧 Subagent Session 仍存在。

### 4.1 允许停止的条件

只有以下情况允许结束当前调度会话：
- 本机分配的 task_pool 全部 Done，且无待处理的 PR/Review/CI/E2E；
- 当前迭代 Exit Criteria 全部满足；
- 剩余任务全部因尚未合并的依赖而 Blocked，且由另一台机器持有上游工作；
- 达到 DOC-042 明确规定的人类审批门禁；
- 安全、数据完整性、凭证泄漏或破坏性操作风险要求立即停机。

**“完成第一个任务”“Subagent 返回一次结果”“当前对话轮次结束”都不是停止条件。**

## 5. 任务粒度与执行计划

每个父任务开始时必须先运行 Task Planner Subagent。它先检查原 Task Card 是否已满足 DoR；若不够细，必须生成任务执行计划，而不是把所有缺口变成用户问题。

### 5.1 子工作包准则

一个 Work Package 必须：
- 对应一个可验证的单一职责结果；
- 有明确输入/输出、完成定义、失败条件和证据；
- 有精确 `write_scopes`，不得和并行包重叠；
- 列出依赖、设计/契约引用和可执行测试命令；
- 能够由一个专业 Subagent 在独立 Session 中完成并报告；
- 不把跨模块、跨工种、大范围目标直接交给单个 Agent。

出现以下任一情况，应拆分 Work Package：超过一个独立模块边界；同时包含需求设计、实现、审查和端测等多个职责；需要修改多个独立契约；多个文件域可以隔离并行；验收条件无法用有限测试命令验证。拆分后父任务验收条件仍全部保留，不能用子任务完成替代父任务验收。

### 5.2 不得过度拆分

单纯机械地每个文件一个任务、将一个简单改动拆成多个 Agent，或在没有独立写范围时强行并行都不允许。最小单元是“可独立验收的交付片段”，而不是“一个文件/一个函数”。

### 5.3 执行计划冻结

Planner Subagent 输出 `Task Execution Plan`，至少列出：父 Task ID 与 Spec SHA、Base SHA、Work Package IDs、每包角色、目标、范围/非目标、写入范围、依赖、接口交接、验收/测试、执行顺序、并行组、风险及需审批事项。主 Agent 只做范围和冲突检查，不重写专业方案。计划改变已批准需求/架构/契约时，必须转为 Plan Change Request，不可直接开始实现。

## 6. 标准任务交付流水线

### 6.1 任务预检与规划

主 Agent 选任务后 spawn `Task Planner`；Planner 读任务卡和全部 refs，输出计划和待澄清点。若计划足够明确，主 Agent 记录批准/调度；若不明确，先 spawn 对应 Product/Domain/Architect/Security 专家补齐。只有违反批准基线或涉及人工审批范围时才请求人类。

### 6.2 实施与本地自测

主 Agent 为每个 Work Package spawn Implementer。Implementer：
- 在 `feature/<TASK-ID>/<short-slug>` 专属分支/Worktree 操作；
- 只修改其 `write_scopes`；
- 实现代码、Spike 或相关测试；
- 执行开发者自测、lint、typecheck、unit tests；
- 提交清晰 Commit；推送远端 Feature Branch；
- 创建 PR/MR，提供实现报告、变更文件、测试命令/退出码、限制和证据。

多个 Implementer 只有在完全不重叠的 write_scopes 和独立 Worktree 下才允许并行。否则一个 Implementer 顺序执行 Work Package。

### 6.3 独立 Code Review（CR）

Feature Branch 推送并创建 PR 后，主 Agent 必须 spawn 独立 Code Reviewer。Reviewer 只针对 PR 当前 `head_sha` 审查，不得使用聊天摘要代替 diff。Review 至少检查：需求/任务符合性、架构和契约一致性、正确性、错误处理、安全/隐私、并发/恢复、测试覆盖、可维护性和范围外修改。输出 `APPROVE` 或 `CHANGES_REQUESTED`；每个 Finding 附文件/行、严重级别、影响、复现方法、建议和是否阻塞。

Reviewer 不负责修复自己的 Finding。修复由原 Implementer 的新 Attempt 或独立 Fix Subagent 完成；新 Head SHA 产生后，原 CR/QA/客户端/E2E 证据全部失效，必须重新运行完整必需验证矩阵，不得只重新审查受影响范围。

### 6.4 独立 QA 验证

主 Agent 必须 spawn 独立 QA Verifier，在 PR 精确 Head SHA 上执行任务卡 `test_commands`、相关回归、契约测试、边界和故障场景。报告每条命令、退出码、测试 ID、环境、结果和证据。QA 发现缺陷时创建 Defect/Finding 并回交 Fix Subagent。不能把 Implementer 的自测报告当作独立 QA。

### 6.5 每任务真实客户端操作验证（强制）

Planner 必须先输出 Task Execution Plan Schema V2 的六类 `verification_matrix`；每类明确 required/not_applicable、执行角色、理由和证据要求，真实客户端 Gate 永远 required；矩阵通过 Schema 校验前不得 spawn Implementer。

每个任务必须 spawn 独立 `Client Operation Verifier`：每个 Task ID 在 PR 合并前都必须 spawn 一个与 Implementer、CR、QA 均不同 Session 的 Client Operation Verifier。它是每任务必需 Gate，不是可选的 E2E 附加项。

执行步骤：
1. 从远端检出本轮 PR 精确 `head_sha`，独立构建/安装该 SHA 的客户端；记录 build ID、版本、OS/架构和依赖 Runtime/Host。
2. 对照任务卡所有 `AC-xx` 与 `client_validation.scenarios`。每条 AC 必须至少对应一个场景；逐条执行，不允许把多个 AC 折叠为“整体可用”。
3. 每个 Task Execution Plan 场景必须含 `scenario_mode`、`preconditions`、`ui_steps`、`expected_result`、`failure_or_recovery` 和 `cleanup_steps`；纯文档/流程任务若无运行时代码变更，可用 `client_regression_smoke`，但必须填写 `mode_rationale` 并真实执行核心用户流程。缺任何一项或缺少可执行 GUI 步骤时，退回 Planner，DoR 不通过。
4. 必须在真实桌面窗口中通过鼠标、键盘或驱动真实 GUI 的自动化完成操作；沿真实客户端路径触达变更代码，检查 UI、状态变化和用户可观察副作用。
5. 后台/基础设施任务没有正式页面时，使用真实客户端内 Dev/Diagnostics Screen；该页面必须调用本次变更的真实服务/组件，不得用 Mock UI、curl、直接 API/IPC 或 CLI-only 代替。
6. 逐场景记录步骤、expected/actual、PASS/FAIL、截图/录屏、脱敏日志、Tester Session、Client Build ID 和 `tested_commit_sha`。
7. 输出 Client Operation Report 和结构化 `client_operation_validation`。报告缺失、场景未覆盖、Head SHA 不匹配或未真正启动客户端，一律 NOT_TESTED/BLOCKED，不可合并。

### 6.6 E2E / 端测（额外门禁，不替代客户端操作验证）

任务卡或迭代要求跨进程、真实 OS、真实 ACP Host、权限弹窗、安装/升级、多机器或完整用户流程时，必须额外 spawn E2E/Device Tester。该角色使用目标 OS/设备/Host 和精确 Commit，保存录屏、日志、环境和结果。缺少实机时结果只能为 `NOT_TESTED` 或 `BLOCKED`；E2E 通过不能替代每任务 Client Operation Verifier 的 PASS。

### 6.7 集成、合并与分支清理

所有必需 CR/QA/真实客户端操作验证/E2E 和 CI 通过后，主 Agent spawn Integration/Release Subagent：
1. fetch 最新远程默认分支；
2. 将 PR 更新到最新基线，解决冲突；
3. 若 Head SHA 改变，全部旧验证证据失效，必须重新执行完整必需验证矩阵（CR、自动化、集成/契约/回归、真实客户端操作和适用专项），不得只补跑失败项；
4. 检查 PR 所有 Gate、任务 ID 和 Completion Evidence；
5. 按仓库保护策略使用 Merge Queue/普通受控合并；禁止绕过保护和 force push；
6. 取得并验证 Merge Commit 已可从 `origin/<default>` 到达；
7. 将父任务状态更新为 Done，并将测试/Review/Merge Evidence 固化到记录；
8. 删除已合并远端 Feature Branch；清理该 Subagent 自己创建且工作区干净的本地 Worktree/Branch；
9. 输出 Merge & Cleanup Report。

远端分支删除失败时任务代码可以视为已合并，但 Cleanup 状态必须保持 `pending` 并继续重试/报告；不得虚报删除完成。未合并分支不得删除。

## 7. 主 Agent 的进度管理

每个活动任务至少跟踪以下状态：

`ready(main) → claimed(main, remotely_confirmed) → planning/implementing(feature branch) → pushed → cr_qa_client_verification → changes_requested → fixing → full_reverification → merge_ready → merged(main, merge_sha_verified) → completed(main, remotely_confirmed) → cleanup_complete → next_claim_allowed`

异常状态：`blocked`、`waiting_dependency`、`human_approval_required`、`subagent_runtime_unavailable`。

主 Agent 的看板/报告最少包含：任务池总量、queued/active/blocked/done 数量、每个任务当前阶段、当前子 Agent 角色和 Session、PR URL、Head SHA、CR/QA/Client Operation/E2E 验证状态、验证 Head SHA、修复轮次、阻塞原因、下一步和预计依赖（不编造时间）。每轮调度要更新并保存 Run Ledger，建议路径 `docs/iterations/<ITERATION>-orchestration-session.md`。Run Ledger 只记录工作状态和证据，不记录私有模型思维链、系统提示、密钥或敏感环境变量。

## 8. 失败恢复与重试

- Subagent 崩溃：保留其分支和 Worktree；记录 Attempt 失败；由新 Subagent 使用新 Session 恢复，先 fetch 和检查工作树，不覆盖不明改动。
- CI/测试/客户端操作验证失败：分类为环境问题、确定性代码缺陷、flaky test、规格问题；有 Finding/Defect 必须交 Fix Subagent，产生新 Head SHA 后重跑完整必需验证矩阵（CR、自动化、集成/契约/回归、真实客户端操作和适用专项），不能只重跑失败项，也不能无限重试。
- PR 冲突：由 Integration Subagent 或 Fix Subagent 解决；冲突涉及语义选择时提交 CR/ADR。
- 网络/Host 断连：标记 Unknown/Blocked；不能把连接断开视作任务成功或 Agent 已停止。
- 同一问题连续两次没有进展：主 Agent 聚合日志和尝试记录，交专家 Subagent 分析；达到配置上限后升级，不反复做相同无效尝试。
- 任何新 Session/新 Attempt 必须记录 parent task、前一 Attempt 和继承的 Commit SHA。

## 9. Subagent 结果契约

子 Agent 必须按 `docs/templates/subagent-task.md` 接收范围，从 DOC-043 路由矩阵选择且仅选择一个 `docs/templates/roles/*.md` 专业模板，并按 `docs/templates/subagent-result.md` 交付。主 Agent 不接受“做完了”“测试没问题”这种无证据摘要。缺少结构化报告、精确 Commit 或测试退出码视为未完成。

## 10. 最低验收

本规范落地后必须通过：
- 自动化文档测试证明主 Agent 禁止实现、CR/QA/Client Operation/E2E 必须独立 Subagent；
- 每个任务都在精确 PR Head SHA 上完成真实客户端 GUI 操作验证，且每次修复后完整必需验证矩阵重新 PASS；
- 每个迭代在全部任务合并后运行集成候选版本的真实客户端 Demo/Smoke/Regression，并保存证据；
- 至少一个真实支持 Subagent/多进程 Agent CLI 的 Host 完成 Spawn/Join/独立 Session 演练；
- 一个任务完成后同一主 Agent 自动扫描并调度第二个 Ready 任务；
- Implementer Push/PR 后，CR、QA、必要的 E2E 由不同 Session 完成；
- 合并前检查 Head SHA 和全部 Gate；合并后验证 Merge SHA、删除远端功能分支；
- 主 Agent 中断重启后可以从远程 main 的 Task Claim/Completion、Git/PR/Run Ledger 恢复；同一 Controller 未完成 Claim 必须恢复原任务，不得再领取/覆盖；
- 一轮 I0.1 task_pool 能连续推进，除非遇到明示的依赖、人类审批或环境 Blocker。


## V1.9.2 每任务真实客户端与修复全验证门禁
详见 `docs/44_每迭代真实客户端验证与开发修复全验证闭环规范.md`。`client_operation_verifier` 是每任务必需工种；任何新 Head SHA 都使旧验证证据失效，必须重跑全部必需验证方式。每个迭代退出还要求所有任务 Client Report PASS 和最新集成候选客户端的真实 Demo PASS。


## V1.9.2 强制任务与迭代客户端验证
每个任务必须由独立 Client Operation Verifier 在真实客户端 GUI 上验证全部场景；所有迭代退出必须有最新集成候选版本的真实客户端 Demo/Smoke/Regression。任何修复新 SHA 都使旧验证证据失效并触发完整必需验证矩阵重跑，直至全部 PASS。详见 `docs/44_每迭代真实客户端验证与开发修复全验证闭环规范.md`。

## 迁移注记（PROC-001 v1.2，2026-12）：单机双工位编排（additive）

> 本节为 additive 补充；第 1–10 节与 V1.9.2 各节全部条款保持不变，尤其「Implementer、CR、QA、Client Operation Verifier、E2E 必须至少是不同的 Agent Session」与「Implementer 永不评审/合并自己的 PR、Verifier 必须为独立会话」两条身份边界不因减角色而放松。细则见 [PROC-001 v1.2](46_任务事务成本优化与快速推进方案.md) §0.1/§3.7。

- **单机拓扑**：一个 Orchestrator，`workstations=2`（默认；编译等待持续 <30% 时可申请第 3 工位，需放开 `max_parallel_implementation_subagents`）。第二台机器已于 2026-12-14 退役，`.maestro/bootstrap-assignments.yaml` 合并为单条 assignment；§2.3 的两机分工保留为多机场景的历史描述，当前主拓扑按本节执行。故障用同机冷启动 + `scripts/resume.py` 恢复，不设常备备机。
- **每任务 2 个 Subagent**：Implementer（实现 + 自测）与独立 Verifier（CR、QA、自动化/集成/契约/回归、每任务客户端门，PASS 后执行合并）。Orchestrator 只调度不实现；执行计划由 Orchestrator 只读编制并经 `scripts/dor_precheck.py` 机器校验，不再每任务固定开 Planner/Architect/Domain/Security/E2E 会话（这些角色模板仍在 `docs/43`，按需临时调用）。合并可由 Verifier 执行，但身份边界不变。
- **编译串行、共用 `CARGO_TARGET_DIR`**：所有工位共用同一 `CARGO_TARGET_DIR`（如 `~/maestro-target`）与 pnpm 全局 store，借助 cargo 文件锁自然串行并复用增量产物；编译等待占比 >40% 时降工位而不是加工位。
- **写范围相交检测**：同机各工位 `write_scopes` 必须两两不相交（`scripts/dor_precheck.py --conflicts`），相交则排队；每工位独立 worktree + 独立 claim epoch。单机下这是必选项，因为已无第二台机器隔离冲突。

