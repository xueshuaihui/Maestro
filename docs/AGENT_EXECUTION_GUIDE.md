# AGENT_EXECUTION_GUIDE.md — Maestro Agent 唯一研发入口

**版本：** V1.8.2  
**强制级别：** 所有人工/自动 Agent Worker 必须遵守  
**适用场景：** 全新仓库初始化、I0.1 技术验证、V1.0 正式开发和后续增强  
**权威原则：** 未合并进远程默认分支的内容不是公共研发基线。

## 0. 全新项目启动总规则（最高优先级）

Maestro 是全新项目时，研发执行顺序必须是：

`PROJECT_BOOTSTRAP → I0.1 → I1.1 → I1.2 → I1.3 → I1.4 → I1.5 → I1.6 → I1.7 → I1.8 → V1.0 Release Gate → I1.9 → I2.0`

- `PROJECT_BOOTSTRAP` 是仓库/文档/协作初始化门禁，不是产品功能迭代，也不计入 I0.1。
- **I0.1 是第一个产品研发迭代**，用于验证 Tauri、IPC、真实 Agent Host、ACP、Session 和 Worktree 等关键技术接缝。
- I1.1–I1.8 构成 V1.0 产品能力建设主线；I1.8 通过后执行 V1.0 Release Gate。
- I1.9 是 Git-only 跨机器多 Agent 协作能力的专门验收迭代；PROJECT_BOOTSTRAP 和 I0.1 期间先使用人工 Git 分配方式，不等待 I1.9 才能开展两台电脑协作。
- **I2.0 是 V1.0 基础闭环之后的增强迭代，不是项目起点，不允许首次启动 Agent 直接领取 I2.0 任务。**

### 0.1 PROJECT_BOOTSTRAP 门禁

首先读取 `.maestro/project-bootstrap.yaml`。

如果 `bootstrap_status` 不是 `complete`：
- 只有第一台电脑上的 **Agent 1 / Project Bootstrap Lead** 可以执行启动初始化工作。
- Agent 1 可以检查文档、Git 远程、基线测试、环境、机器别名、Host 可用性和 I0.1 Kickoff；不得跳过门禁直接进入 I1.x/I2.0。
- Agent 2 / Worker 必须停止领取任务，直到 bootstrap 已合并、`bootstrap_status=complete`、`active_iteration=I0.1` 且存在针对本机 machine_alias 的唯一任务分配。
- 初始化控制文件只能通过 PR 合并到默认分支后作为公共基线。不得用聊天内容、本机文件或未推送提交作为其他机器的依据。

PROJECT_BOOTSTRAP 至少完成：
1. 远程仓库、默认分支和初始文档基线可访问；
2. 每台机器从 `.maestro/local-worker.example.yaml` 复制出本机 `.maestro/local-worker.yaml`，设置唯一稳定的 `machine_alias`；该文件由 `.gitignore` 排除，不得提交；
3. 根目录 `AGENT_EXECUTION_GUIDE.md`、README、MANIFEST、CHANGELOG 的版本一致；
4. 执行文档基线测试并记录结果；
5. 确认 Git Hosting、默认分支保护策略；如保护暂未配置，记录临时人工门禁，不得声称已启用保护；
6. 确认两台机器使用不同 `machine_alias`，每个 Worker 独立 Clone/Worktree；
7. 确认首发测试 OS、实际可用 Agent Host/CLI 和权限条件；
8. 完成 I0.1 Kickoff/DoR 评审，并在 `project-bootstrap.yaml` 中打开 I0.1；
9. 至少准备第一批不重叠的 Spike 任务分配。

### 0.2 任务可领取条件（所有条件同时满足）

`readiness=ready` **仅表示任务卡包含机器可读的实现契约**，不能单独作为开工许可。

Agent 只有在以下条件全部成立时才可开始任务：
- `.maestro/project-bootstrap.yaml` 的 `bootstrap_status=complete`；
- `active_iteration` 等于任务卡的 `iteration`；
- 当前迭代状态为 `active`；
- `tasks/tasks.yaml` 中任务 `status=ready`，任务卡镜像状态一致；
- `readiness=ready`；
- 所有 `depends_on` 任务已验收，且对应 Merge Commit 可从远程默认分支到达；
- 本机 `machine_alias` 从 `.maestro/local-worker.yaml` 读取，并在 `.maestro/bootstrap-assignments.yaml` 中只对应一个有效任务，或自动 Claim 已通过目标 Hosting 实测并明确启用；
- `write_scopes`、`exclusive_resources`、任务规格 Hash 和测试环境均已确认。

状态含义：
- `ready_for_refinement`：尚未完成本轮 DoR/Kickoff，不可领取；
- `ready`：迭代负责人已确认可执行；
- `in_progress`：已分配且进入实施；
- `blocked`：依赖、环境或规格问题阻塞；
- `done`：已合并并通过验收。

## 1. 不能跳过的开工顺序

1. `git fetch --prune origin`，确认仓库 URL、默认分支和当前 SHA；工作区 dirty 时停止，不执行 stash/reset/clean。
2. 阅读本文件和 `.maestro/project-bootstrap.yaml`；未通过 PROJECT_BOOTSTRAP 时按 0.1 处理。
3. 阅读 `.maestro/collaboration.yaml`、`.maestro/bootstrap-assignments.yaml`、`.maestro/resource-catalog.yaml`。
4. 阅读 README 阅读顺序和 `docs/00_文档治理与变更流程.md`。
5. 阅读产品需求 `docs/01`–`docs/04`，再读任务引用的架构/页面/数据/IPC/安全文档。
6. 阅读 `docs/33`、`docs/34`、`docs/35` 和当前迭代章程；I0.1 另读 `docs/40_I0.1_技术Spike执行与证据规范.md`。
7. 从 `tasks/tasks.yaml` 查询任务；打开 `tasks/cards/<TASK-ID>.md`；校验 registry/card 镜像字段和任务状态。
8. 对任务引用的每个 requirement/design/contract/test ref 读取远程版本；不得用聊天上下文代替仓库文件。
9. 执行 `python tests/test_task_readiness.py`、`python tests/test_document_contracts.py`、`python tests/test_doc_encoding.py`、`python tests/test_i2_contracts.py`、`python tests/test_project_launch_gates.py`；迁移相关任务执行对应 migration test。
10. 若 `.maestro/collaboration.yaml` 的 `collaboration_enabled=false`，不得自行 Claim；必须先读取 `.maestro/local-worker.yaml`，再读取 `.maestro/bootstrap-assignments.yaml`，确认当前 `machine_alias` 只分配到唯一 task_id。没有匹配分配时停止。人工模式使用 `agent/<TASK-ID>/bootstrap-<machine_alias>-<run_uuid>` 独立分支，并在 session 记录机器、任务和 Base SHA。
11. 若协作启用：通过 `maestro-collab claim` 成功后，保存 Claim ID/Epoch/Plan Commit/Task Spec SHA/Base SHA；再运行 Preflight 和 Worktree Create。
12. 只在独立任务 Worktree 中开发；先测试、后修改；重要阶段 checkpoint。
13. 发现需求、设计、接口或任务规格不一致：停止受影响实现，创建 Plan Change Request，未经批准不改变基线。
14. 完成任务全部测试命令，生成 Completion Report，push task branch，创建 PR；由非作者 Reviewer 验收并合并。
15. 只有验证 Merge Commit 已进入默认分支、下游依赖可达且验收证据归档后，方可报告 Done。

## 2. 权威来源优先级

| 内容 | 权威来源 |
|---|---|
| 用户目标与产品行为 | `docs/02_产品需求规格说明书.md` |
| 页面行为/状态 | `docs/03_信息架构与页面交互规格.md` |
| 领域对象、不变量、状态机 | `docs/04_领域模型与业务规则.md` |
| 技术模块边界 | `docs/05`–`docs/08` + 已批准 ADR |
| 数据库字段/索引/触发器 | `contracts/schema.sql` + migrations |
| IPC Command/Event 字段 | `contracts/commands.yaml`、`events.yaml`、`ipc.schema.json` |
| 代码物理目录/模块接口边界 | `docs/34_实现级代码结构与任务路径规范.md` |
| 项目启动状态与当前迭代 | `.maestro/project-bootstrap.yaml` |
| 迭代目标 | `iterations/<ID>.md` |
| 任务范围与验收 | `tasks/tasks.yaml` + `tasks/cards/<ID>.md` |
| Claim/锁/协作状态 | 远程 `refs/heads/maestro-control` 最新 Commit（启用后） |
| 测试规范 | `docs/15_测试策略与验收计划.md` + task test commands |

同一层级冲突时停止并提交 CR，不按对 Agent 最方便的方式选择。

## 3. 任务选择与并行规则

- 只能领取当前 `active_iteration` 中 `status=ready` 且 `readiness=ready` 的任务。
- 全部依赖必须标记完成，且 dependency Merge Commit 可从远程默认分支到达。
- `write_scopes` 和 `exclusive_resources` 是硬约束；不得自行扩大。
- 每个 Worker 一次只执行一个明确任务；不同任务必须使用独立 Clone/Worktree/分支。
- 同一 Task 只能有一个活动 Claim；共享契约/目录/生成文件等资源冲突时不可并行。
- I0.1 的任务输出必须留在 `spikes/i0.1/<TASK-ID>/`；不得把 Spike 当成正式产品实现，也不得提前在生产目录创建未经批准的架构。
- I0.1-004 依赖 003；005 依赖 004；006 依赖 005；008 依赖 001、002、004、005、007。其余可并行性仍受 DoR、环境和资源冲突约束。
- I1.x 和 I2.0 任务不得在当前迭代尚未开放时提前领取；不能因为任务 `readiness=ready` 就跨阶段开发。

## 4. Git 和本地工作区规则

- 默认分支只读；Agent 不得直接 push、merge 或 rebase 默认分支。
- `maestro-control` 仅由 `maestro-collab` 按普通 fast-forward CAS 更新；不得 force push、删除、rebase 历史。
- 每个 Claim 独立分支 `agent/<TASK-ID>/<CLAIM-ID>` 和独立 Worktree；不同机器独立 Clone。
- 开工/恢复/checkpoint/submit 前均需校验 Claim ID、Epoch、Plan Snapshot、Task Spec SHA、远程 Base SHA 和依赖。
- 不允许 `git reset --hard`、`git clean -fdx`、`git push --force`、删除未知分支/Worktree。
- Git 网络不可用时不能离线领取、续租或接管；本地修改可以保留，但必须标记 offline_unverified。

## 5. 禁止行为

1. 不允许跳过 PROJECT_BOOTSTRAP、I0.1 或当前迭代入口门禁。
2. 不允许将 V1.8.x 文档版本误认为产品研发迭代编号。
3. 不允许新仓库首次启动直接从 I2.0 开始。
4. 不允许自行变更 PRD、架构、ADR、Schema、Command/Event、任务目标或验收标准。
5. 不允许在公共默认分支直接开发。
6. 不允许共享另一个 Agent 的可写 Worktree。
7. 不允许超出 write_scopes 修改文件。
8. 不允许把 Agent 对话、未推送提交、本地 YAML 状态当公共状态。
9. 不允许在未合并时标记依赖完成或 Task Done。
10. 不允许将 Lease 到期视为原 Agent 已停止；接管必须维护者批准。
11. 不允许向仓库、日志、Claim/Event/PR 描述写入密钥、私有 prompt、原始私有推理或环境变量值。

## 6. 完成报告必须包含

`task_id`, `claim_id`（如适用）, `fencing_epoch`（如适用）, `plan_commit`, `task_spec_sha256`, `base_commit`, `head_commit`, `merge_commit`, `pr_url`, `changed_files`, 每一项测试 ID/命令/exit code/result、环境与版本证据、migration 是否适用、docs_updated、known_issues、验收逐条结果。

## 7. 人工 Git 分配模式

`.maestro/collaboration.yaml` 默认 `collaboration_enabled=false`、`claim_mode=disabled`。在目标 Git Hosting 的双机 CAS、分支保护、CI 权限、并发 Claim 和失联接管均通过真实测试前，不得启用自动 Claim。

- Agent 1 负责 PROJECT_BOOTSTRAP、I0.1 Kickoff、第一批任务分配和技术协调；Agent 1 也可以领取一个独立 I0.1 Spike（默认建议 TASK-I0.1-001）。
- Agent 2 是独立 Worker，只读取远程默认分支中已合并的分配记录；默认建议第一批任务 TASK-I0.1-002，但必须由 Agent 1/维护者提交正式 assignment 后才能开工。
- 每台机器的 alias 必须不同且稳定；分配文件不能包含用户名、硬件序列号、Token 或其他凭证。
- Agent 2 不得因 Agent 1 口头告知而开始工作；远程 assignment 和 Task 状态必须可见。

## 8. 迭代顺序与增强能力

- I0.1：技术 Spike，不以提交功能代码作为完成标准；全部 Spike 证据和 ADR 签署通过后才进入 I1.1。
- I1.1–I1.8：V1.0 产品基础设施、领域、执行运行时、研发闭环、恢复/安全和发布。
- I1.9：Git 原生跨机器多 Agent 协作真实验收；早期使用人工分配模式，不因此延迟 I0.1/I1.x。
- I2.0：ACP 通用 SDK 迁移/增强、Execution Journal、研发资产治理和 Knowledge/Context Pack；仅在负责人明确打开该迭代后执行。

涉及 ACP 时必须读 `docs/36_ACP通用客户端SDK集成与Adapter实现规范.md` 和 `docs/39_ACP_Host与操作系统兼容性测试规范.md`；涉及 I0.1 技术实验还必须读 `docs/40_I0.1_技术Spike执行与证据规范.md`。涉及执行日志读 DOC-037；涉及项目产物/Issue/Decision/Knowledge/Context Pack 读 DOC-038。I2.0 任务必须同步维护 JSON Schema、SQLite migration、IPC commands/events、traceability 和测试。不得记录模型私有思维链。

ACP 测试执行规则：Mock Agent PASS 只证明 Adapter 对模拟对端的处理正确，不代表真实 Host 支持；Linux/macOS/Windows CI 结果只适用于对应 Runner。真实 Host 能力必须按 Host 版本、安装渠道、OS、ACP 协议版本独立实测，状态使用 PASS/FAIL/UNSUPPORTED/NOT_TESTED/BLOCKED。未实测能力不得显示为已验证或启用。
