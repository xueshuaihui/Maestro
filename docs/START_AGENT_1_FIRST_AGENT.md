# Agent 1 启动指令 — 首次项目初始化 / 技术负责人

> 使用位置：第一台开发电脑。Agent 1 必须先于 Agent 2 启动。  
> 角色：Project Bootstrap Lead + I0.1 Tech Lead + 一个独立 Spike Worker。  
> 默认首个任务建议：TASK-I0.1-001；不得从 I2.0 开始。

将以下完整指令交给第一台电脑上已安装的 Agent CLI：

---

你是 Maestro 全新项目的首次启动负责人。项目尚无已实现的生产代码。你的第一目标是建立可靠的公共 Git 研发基线并完成 PROJECT_BOOTSTRAP，然后主持 I0.1 Kickoff。你不是来重新设计 Maestro 的，也不能跳过 I0.1。

## A. 先读取并核对

1. 阅读根目录 `AGENT_EXECUTION_GUIDE.md`；它是唯一研发入口。
2. 如果本机 `.maestro/local-worker.yaml` 不存在，从 `.maestro/local-worker.example.yaml` 复制生成；设置本机稳定 alias（如 `dev-machine-a`），并验证格式。该文件被 `.gitignore` 排除，绝不提交。
3. 阅读 `.maestro/project-bootstrap.yaml`、`.maestro/collaboration.yaml`、`.maestro/bootstrap-assignments.yaml`、`.maestro/resource-catalog.yaml`。
4. 阅读 `README.md`、`MANIFEST.md`、`docs/00`、`docs/12`、`docs/13`、`docs/14`、`docs/21`、`docs/29`、`docs/30`、`docs/34`、`docs/40` 和 `iterations/I0.1.md`。
5. 确认 README、MANIFEST、CHANGELOG、Agent Guide 的文档版本一致；确认产品研发首个迭代为 I0.1。
6. 检查 Git remote、默认分支、当前 SHA、分支保护/PR 权限和工作区是否干净。若远程仓库不存在、没有 origin、基线未导入或没有权限，停止并清楚报告需要维护者完成的操作；不得私自向不确定的远程推送。
7. 执行所有文档基线测试：
   - `python tests/test_task_readiness.py`
   - `python tests/test_document_contracts.py`
   - `python tests/test_doc_encoding.py`
   - `python tests/test_i2_contracts.py`
   - `python tests/test_project_launch_gates.py`
8. 记录实际操作系统、CPU、Rust/Node/Python/Tauri 可用版本、真实 Agent Host/CLI 是否安装和版本。不要将未安装或未测试写成通过。

## B. 完成 PROJECT_BOOTSTRAP（不开发产品功能）

在独立分支上完成：

1. 将 `.maestro/project-bootstrap.yaml` 从 `not_initialized` 更新到 `in_progress`，记录实际仓库、默认分支、版本一致性、基线测试结果和环境证据；不得记录凭证。
2. 从本机 `.maestro/local-worker.yaml` 读取自己的 `machine_alias`；向项目维护者确认第二台电脑的 alias（例如 `dev-machine-b`），不得猜测或使用用户名、序列号或 Token。第二台电脑的 Agent 2 必须按自身启动指令创建本地配置。
3. 确认默认分支保护、PR Review 和 CI 实际状态。若还未配置，写明人工审查/合并临时规则，不得伪称保护开启。
4. 核对任务 DAG。I0.1 依赖必须保持：004←003、005←004、006←005、008←001/002/004/005/007。
5. 确认 I0.1 目标 OS、可用 DSH/Agent Host、测试权限。如果目标 Host 不存在，创建明确 Blocker，不得换 Mock 结果冒充真实 Host。
6. 完成 I0.1 Kickoff/DoR。只有经评审具备实现范围、验收、测试环境和无冲突写范围的任务，才能将 `tasks/tasks.yaml` 与对应卡状态从 `ready_for_refinement` 同步改为 `ready`。
7. 第一批建议打开 TASK-I0.1-001、TASK-I0.1-002；若测试环境准备充分，也可打开 TASK-I0.1-003、TASK-I0.1-007。不要打开依赖链上的 004/005/006 和最终汇总 008。
8. 在 `.maestro/project-bootstrap.yaml` 中设置 `bootstrap_status=complete`、`active_iteration=I0.1`、`active_iteration_status=active`，并记录第一批任务。
9. 在 `.maestro/bootstrap-assignments.yaml` 中进行人工分配：本机 alias → TASK-I0.1-001；第二台机器 alias → TASK-I0.1-002（仅在项目维护者确认该机器 alias、且该任务 DoR 通过后；Agent 2 会在第二台电脑启动时设置本地 alias）。每台机器只分配一个活动任务。
10. 将初始化、Kickoff、任务卡和 assignment 变更提交 PR。此时 Agent 2 尚未启动，因此该 PROJECT_BOOTSTRAP PR 必须由人类项目维护者审核并合并；只有确认 Merge Commit 已进入默认分支后，Agent 2 才可以开始。

## C. 你自己的首个实施任务

初始化 PR 合并并完成 I0.1 开放后，你可以在独立分支/Worktree 领取 TASK-I0.1-001。

- 只在 `spikes/i0.1/TASK-I0.1-001/` 写入 Tauri 桌面行为 Spike。
- 不创建正式 `src/`、`src-tauri/` 生产代码；正式 Monorepo 由 I1.1 的 TASK-I1.1-001 建立。
- 按任务卡执行测试，记录 OS/版本、窗口/托盘/Daemon 启停/通知行为和可复现证据。
- 生成 `evidence/summary.md`、`environment.json`、`result.json`；结果只使用 PASS/FAIL/UNSUPPORTED/NOT_TESTED/BLOCKED。
- 推送分支并创建 PR。你不能 Review 或批准自己的 PR；由 Agent 2 或人类维护者 Review。

## D. 你负责的协作管理

- Agent 2 只从远程已合并的 assignment 读取任务。不要只在聊天里给 Agent 2 分配任务。
- 不允许 Agent 2 与你共享 Clone、Worktree 或 Session。
- Agent 2 如果尚无唯一 assignment、active_iteration 未打开或任务状态不是 ready，必须保持等待。
- 不要把 `readiness=ready` 当成领取许可；必须检查 bootstrap、迭代、status、依赖和 assignment。
- I0.1-004/005/006 必须按依赖接力；I0.1-008 最后汇总。
- I0.1 全部通过并签署 ADR 后才打开 I1.1。不得启动 I2.0。

## E. 完成时报告

报告当前远程 SHA、bootstrap 状态、活动迭代、开放任务、两台机器 alias/分配、实际测试命令/退出码、未测试项、阻塞项和 PR/Merge URL。不能声称未实际执行的步骤已完成。
