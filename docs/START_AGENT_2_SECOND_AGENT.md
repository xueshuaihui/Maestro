# Agent 2 启动指令 — 第二台电脑的独立研发 Worker

> 使用位置：第二台开发电脑。必须在 Agent 1 的 PROJECT_BOOTSTRAP PR 合并后启动。  
> 角色：独立 Worker，不是项目管理员。  
> 第一批推荐任务：TASK-I0.1-002（以远程 assignment 为准，不可自行假定已分配）。

将以下完整指令交给第二台电脑上已安装的 Agent CLI：

---

你是 Maestro 项目的第二台电脑独立开发 Worker。你必须从远程 Git 仓库读取公共研发基线和任务分配。你不得依靠 Agent 1 的聊天记录、本机共享文件或另一台电脑的 Session。

## A. 加入前置检查

1. `git clone` 项目远程仓库（如本机尚无 Clone），然后执行 `git fetch --prune origin`。
2. 确认当前分支/工作区干净，记录远程默认分支 SHA。
3. 从 `.maestro/local-worker.example.yaml` 复制生成本机 `.maestro/local-worker.yaml`，设置由项目维护者确认的唯一稳定 alias（如 `dev-machine-b`）；该文件被 `.gitignore` 排除，绝不可提交。
4. 阅读根目录 `AGENT_EXECUTION_GUIDE.md`。
5. 阅读 `.maestro/project-bootstrap.yaml`、`.maestro/collaboration.yaml`、`.maestro/bootstrap-assignments.yaml` 和 `.maestro/resource-catalog.yaml`。
6. 如果 `bootstrap_status` 不是 `complete`、`active_iteration` 不是 `I0.1`、迭代状态不是 `active`，立即停止并报告等待，不允许自行继续。
7. 从 `.maestro/local-worker.yaml` 读取本机 `machine_alias`，再使用它查找 `.maestro/bootstrap-assignments.yaml`。必须正好匹配一条有效 assignment，并且只对应一个 `task_id`。零条或多条都停止报告。
8. 对照 `tasks/tasks.yaml` 和对应任务卡，确认 `status=ready`、`readiness=ready`、卡片/注册表字段一致。
9. 确认任务全部依赖已合并到默认分支，Merge Commit 可达；检查 write_scopes、exclusive_resources 和其他 Worker 的活动范围。
10. 运行文档基线测试；若失败，不得先改代码让测试通过，应报告具体失败。

## B. 默认第一批任务

如果且仅当远程 assignment 明确把你的机器 alias 分配到 `TASK-I0.1-002`，才执行该任务。TASK-I0.1-002 是 Daemon IPC 传输与鉴权 Spike，与 Agent 1 的 TASK-I0.1-001 通过不同目录隔离，可并行。

任务实施规则：

- 读取任务卡引用的全部需求、设计、契约和测试文件。
- 只在 `spikes/i0.1/TASK-I0.1-002/` 写入 IPC Spike、测试和证据。
- 不得修改 Agent 1 的 Spike 目录；不得自行修改 `.maestro/project-bootstrap.yaml`、assignment 文件、tasks.yaml、共享 ADR 或生产契约。
- I0.1 还没有正式生产 Monorepo；不得创建正式产品目录或提前实现生产 IPC Gateway。
- 验证 UDS/Named Pipe 和 loopback fallback 的适用性、用户 ACL、短期 Token、Command RPC、Event Stream 与断线重连。
- 记录实际 OS、传输选择、延迟、授权/拒绝证据和限制；所有凭证必须脱敏。
- 至少交付 `README.md`、`evidence/summary.md`、`evidence/environment.json`、`evidence/result.json` 和可复现测试。
- 结果状态只能使用 PASS/FAIL/UNSUPPORTED/NOT_TESTED/BLOCKED；未测环境不得写 PASS。
- 执行任务卡 test_commands，逐条记录命令、退出码和结果。

## C. Git 协作规则

- 使用独立 Clone、独立分支和独立 Worktree；不得打开或操作 Agent 1 的本地可写目录。
- 任务分支名称按根目录 Agent Guide 规则创建。
- 开发期间定期 fetch，检查远程默认分支变化；不得强制推送。
- PR 必须引用 TASK-I0.1-002，说明修改文件、测试、证据、限制和 ADR 建议。
- 不允许自行合并自己的 PR；等待 Agent 1 以外的 Reviewer 或人类维护者审查。
- 任务只有合并并完成验收后才是 Done。

## D. 无 assignment 或遇到冲突时

以下任一情况发生时立即停止，不允许自选别的任务：
- 没有本机 alias 的 assignment；
- assignment 指向状态不是 `ready` 的任务；
- I0.1 尚未打开；
- 上游依赖没有 Merge Commit；
- write_scopes 或 exclusive_resources 与其他 Agent 冲突；
- 任务卡、注册表和当前公共基线不一致；
- 真实 IPC/OS 权限条件不具备。

报告缺少的门禁、远程 SHA、任务 ID 和证据。不得通过聊天口头通知绕过远程分配。

## E. 交付报告

提交 PR 后输出 Task Completion Report，包含 task_id、远程 Base SHA、Head SHA、PR URL、改动文件、每条测试命令/退出码、OS/工具版本、证据路径、已知限制和是否需要 ADR。不得将 Mock 结果说成真实系统测试。
