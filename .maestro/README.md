# Maestro Git-Native Agent Collaboration

本目录为协作状态与公共计划在 Git 仓库中的镜像入口。全新仓库必须先按 `.maestro/project-bootstrap.yaml` 完成 PROJECT_BOOTSTRAP，再开放 I0.1；不得从 I2.0 启动。当前文档包的权威任务目录仍为 `docs/tasks/tasks.yaml` 和 `docs/tasks/cards/`；不要在此复制维护第二份任务状态。

强制入口：根目录 `AGENT_EXECUTION_GUIDE.md`。主 Agent 必须采用 Orchestrator + Subagent 模式，具体实现/CR/QA/E2E/合并均委派给独立子 Agent；完整规范见 `docs/41`、`docs/42`。
项目启动状态：`project-bootstrap.yaml`。
执行入口：根目录 `AGENT_EXECUTION_GUIDE.md`（§1.2 启动自检、§14 单机故障恢复）；事务层规范：`docs/46_任务事务成本优化与快速推进方案.md`。
Subagent 编排配置：`agent-orchestration.yaml`；机器任务池分配：`bootstrap-assignments.yaml` 的 `task_pool[]`。
协议：`docs/29_Git原生跨机器多Agent协作协议.md`；主分支 Claim/Completion 详细规范：`docs/45_主分支任务领取与完成状态闭环规范.md`。
一致性规则：`docs/30_公共研发计划与Agent执行约束.md`。

协作配置与 Schema：`collaboration.yaml` 由 `schemas/collaboration.schema.json` 校验；单 Task Claim/Completion 字段由 `schemas/task-claim.schema.json` 校验。`collaboration_enabled=false` 且 `claim_mode=disabled`，直到目标 Git Hosting 双机真实并发、路径权限、分支保护及状态回写验收完成。

任务状态唯一权威为 `docs/tasks/tasks.yaml`，且只有 `origin/main` 中的状态才生效。先在 main 将 `status` 更新为 `claimed` 并远程确认，之后才能创建功能分支；功能 PR 合入 main 后，再在 main 将状态更新为 `completed` 并远程确认，之后当前 Controller 才能领取下一任务。禁止第二份 Claim Registry 或 `maestro-control` 分支。详细流程见 `docs/45_主分支任务领取与完成状态闭环规范.md`。

## 每台机器的本地 Worker 身份

每台开发电脑首次 Clone 后，执行 `cp .maestro/local-worker.example.yaml .maestro/local-worker.yaml`，并设置唯一稳定的 `machine_alias`。Agent 1、Agent 2 必须使用不同 alias。`.maestro/local-worker.yaml` 已加入根目录 `.gitignore`，不得提交；远程 assignment 只保存 alias 和任务，不保存机器个人信息或凭证。

运行时能力不得只写 `auto-detect`：按 `.maestro/local-worker.example.yaml` 复制后，应将 spawn、wait/join、独立 Session、受限上下文、结构化结果、独立 Worktree 和 controller_continuation 逐项实测，并更新 `runtime_probe`。具体角色 Prompt 见 `docs/templates/roles/`；任务/工种路由见 `docs/43`。
