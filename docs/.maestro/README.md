# Maestro Git-Native Agent Collaboration

本目录为协作状态与公共计划在 Git 仓库中的镜像入口。全新仓库必须先按 `.maestro/project-bootstrap.yaml` 完成 PROJECT_BOOTSTRAP，再开放 I0.1；不得从 I2.0 启动。当前文档包的权威任务目录仍为 `tasks/tasks.yaml` 和 `tasks/cards/`；不要在此复制维护第二份任务状态。

强制入口：根目录 `AGENT_EXECUTION_GUIDE.md`。
项目启动状态：`project-bootstrap.yaml`。
两台机器启动说明：根目录 `START_AGENT_1_FIRST_AGENT.md` 与 `START_AGENT_2_SECOND_AGENT.md`。
协议：`docs/29_Git原生跨机器多Agent协作协议.md`。
一致性规则：`docs/30_公共研发计划与Agent执行约束.md`。

目标实施仓库应在此目录下启用 `coordination/claims/` 与 `coordination/events/`，并通过 CAS ref 或串行 Claim PR 实现原子领取。具体策略须在目标 Git Hosting 上通过并发测试后启用。

## 每台机器的本地 Worker 身份

每台开发电脑首次 Clone 后，执行 `cp .maestro/local-worker.example.yaml .maestro/local-worker.yaml`，并设置唯一稳定的 `machine_alias`。Agent 1、Agent 2 必须使用不同 alias。`.maestro/local-worker.yaml` 已加入根目录 `.gitignore`，不得提交；远程 assignment 只保存 alias 和任务，不保存机器个人信息或凭证。
