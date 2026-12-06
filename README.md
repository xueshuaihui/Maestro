# Maestro 研发文档体系 V1.10.0 — 持续执行、真实客户端验证与全闭环版

**状态：** Implementation Candidate；研发文档基线，尚未代表产品代码已实现。  
**首个产品研发迭代：** I0.1（技术验证）；不是 I2.0。

## 正确启动顺序

`PROJECT_BOOTSTRAP → I0.1 → I1.1 → I1.2 → I1.3 → I1.4 → I1.5 → I1.6 → I1.7 → I1.8 → V1.0 Release Gate → I1.9 → I2.0`

- `PROJECT_BOOTSTRAP`：新仓库、文档、Git 默认分支、基线测试、工具环境和双机机器别名初始化。
- `I0.1`：首个产品研发迭代，执行 Tauri、IPC、真实 Host/ACP、Session 和 Worktree 技术 Spike。
- `I1.1–I1.8`：V1.0 产品能力建设。
- `I1.9`：Git-only 多 Agent 协作能力真实验收。
- `I2.0`：V1.0 之后的 ACP SDK、执行 Journal 和知识沉淀增强，不能作为新项目启动迭代。

## 从零开始项目（实际操作顺序）

1. 项目维护者在选定的 Git Hosting 创建一个空远程仓库，并将本压缩包解压后的**目录内容**作为仓库根目录提交到默认分支；不要把 ZIP 文件作为仓库内容。
2. 在第一台电脑 Clone 仓库，执行 `cp .maestro/local-worker.example.yaml .maestro/local-worker.yaml`，设置本机唯一 `machine_alias`（例如 `dev-machine-a`），并配置 `agent_runtime`（CLI、Subagent Launch Mode、并发数）。该本地文件已被 `.gitignore` 排除，不得提交。
3. 把 `START_AGENT_1_FIRST_AGENT.md` 完整交给第一台电脑的 Agent CLI。Agent 1 执行文档基线检查、PROJECT_BOOTSTRAP 和 I0.1 Kickoff；将初始化状态、首批任务状态及人工 assignment 提交 PR，由人类项目维护者审核并合并（此时 Agent 2 尚未启动）。
4. 在第二台电脑独立 Clone 仓库，执行同样的本地配置复制，设置不同 alias（例如 `dev-machine-b`）和本机 `agent_runtime`。
5. 只有当 Agent 1 的 PROJECT_BOOTSTRAP PR 已合并、远程 `project-bootstrap.yaml` 开放 I0.1，且 assignment 明确分配到第二台机器 alias 后，才把 `START_AGENT_2_SECOND_AGENT.md` 交给第二台电脑的 Agent CLI。
6. 两台电脑各自读取互斥 `task_pool`，主 Agent 持续调度池内多项任务；每个具体角色由独立 Subagent/CLI 子进程在独立 Worktree/分支执行。所有成果通过 PR 合并进入公共默认分支。没有远程 task_pool assignment 时，Agent 2 必须等待，不得自行挑池外任务。

## 代码构建与验证

文档基线只描述流程；**代码与 CI 的实际构建说明见 `BUILD.md`**（I1.1 起生效）：
**仓库根即项目根**，Rust workspace 在 `src-tauri/`，前端工作区在 `src/`，契约在
`contracts/`，CI 在 `.github/workflows/`，`docs/` 只放规格、任务、迭代记录与真机证据。
干净 clone 后按 `BUILD.md` 第 2 节顺序执行即可完成构建与全部检查。

## Agent 唯一入口

根目录 `AGENT_EXECUTION_GUIDE.md`。首次启动提示见：
- `START_AGENT_1_FIRST_AGENT.md`：第一台电脑的 Project Orchestrator。
- `START_AGENT_2_SECOND_AGENT.md`：第二台电脑的 Workstream Orchestrator。

## 多 Agent 持续执行（V1.10.0）

**V1.10.0 任务领取硬门禁**：所有 Claim/Completion 状态只以远程 `main:docs/tasks/tasks.yaml` 为准。必须先把任务更新为 `claimed` 并确认同步到远程 main，才能创建功能分支；任务 PR 合入 main 且 Merge SHA 验证后，再在 main 更新 `completed` 并远程确认，才允许领取下一项。功能 PR 不得修改任务状态文件。详见 `docs/45_主分支任务领取与完成状态闭环规范.md`。

两个启动 Agent 都是 Orchestrator，不是直接编码的 Worker。它们必须检测 Subagent/独立 CLI 子进程能力，按 task_pool 持续推进任务；每个父任务经过 Planner → Implementer → Push/PR → 独立 CR → 独立 QA → **每任务必需的 Client Operation Verifier（真实 GUI）** → 适用 E2E/专项 → Fix/全量重验循环 → Integration/Merge/分支清理后，自动继续下一项。每一条 AC 都必须映射到至少一个独立 GUI 场景。详细规范见 `docs/41`、`docs/42`、`docs/43`；20 个工种有独立角色 Prompt 模板，统一位于 `docs/templates/roles/`。无子 Agent 创建/等待能力时必须报告 BLOCKED，不得主 Agent 自己代做。

## 关键控制文件
- `.maestro/project-bootstrap.yaml`：项目初始化状态与当前开放迭代。
- `.maestro/local-worker.yaml`：每台电脑自己的机器别名配置（本地文件，不提交）；模板为 `.maestro/local-worker.example.yaml`。
- `.maestro/bootstrap-assignments.yaml`：每台机器的互斥 task_pool 人工分配；一个主 Agent 可连续调度池内多项任务。
- `.maestro/agent-orchestration.yaml`：主 Agent 只编排，具体实现/CR/QA/E2E/合并由 Subagent 执行。
- `.maestro/local-worker.yaml`：本机运行时探测；必须把 spawn/join、Session 隔离、Worktree、结构化结果和持续调度能力逐项实测，不得将 auto-detect 当作通过。
- `docs/templates/roles/`：产品、规划、架构、前后端、Daemon、Adapter、CR、QA、端测、集成发布等独立工种模板。
- `.maestro/collaboration.yaml`：Git-only 协作功能状态；真实 Hosting 验证前保持关闭。
- `docs/tasks/tasks.yaml`：机器可读任务注册表；`readiness=ready` 只表示规格完整，`status=ready` 且迭代开放才可领取。

## I0.1 Spike 规则

I0.1 的试验代码必须隔离到 `docs/spikes/i0.1/<TASK-ID>/`；正式 Monorepo 和生产代码目录由 I1.1 建立。I0.1 的任务依赖与证据要求见 `docs/40_I0.1_技术Spike执行与证据规范.md`。

## 当前工程基线
- 数据库 Schema：1.4.0；Migration：0004_v1_3_to_v1_4.sql。
- ACP：官方 Rust SDK，生产协议稳定 v1；Host 能力必须逐个真实测试。
- 任务目录：128 项任务卡、360 条结构化验收标准（AC）和 360 个逐条映射的真实客户端操作场景；完整实现契约不等于当前均可领取。
- ACP Host × OS 测试规范：`docs/39_ACP_Host与操作系统兼容性测试规范.md`。
- ACP / Execution Journal / Knowledge 设计：`docs/36`–`docs/38`。

## 文档基线验证

```bash
python tests/test_task_readiness.py
python tests/test_document_contracts.py
python tests/test_doc_encoding.py
python tests/test_i2_contracts.py
python tests/test_project_launch_gates.py
python tests/test_agent_orchestration_contracts.py
python tests/test_client_validation_contracts.py
```

I0.1 最终退出门禁运行 `python tests/test_i0_1_evidence.py`。真实 ACP Host、目标 OS、Git Hosting 和 UI E2E 仍需在真实环境执行；文档与本地模拟测试不替代实机验证。


## V1.10.0 每任务真实客户端验证闭环
每个任务必须由独立 Client Operation Verifier 在真实桌面客户端执行全部验收场景；每个 Task Execution Plan 必须用 `verification_matrix` 明确列出 CR、自动化、集成/契约/回归、真实客户端、适用 E2E/OS/Host、安全/性能/可访问性等验证方式及 required/not_applicable 理由（真实客户端不得 not_applicable）；每次修复的新 Head SHA 都必须重跑完整必需验证矩阵；每个迭代退出前必须在集成候选版本上完成真实客户端 Demo/Smoke/Regression。Task Execution Plan Schema 已升级为 V2，六类 `verification_matrix` 缺一不可；真实客户端验证永远 required。详见 `docs/44_每迭代真实客户端验证与开发修复全验证闭环规范.md`。
