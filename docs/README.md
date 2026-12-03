# Maestro 研发文档体系 V1.8.2 — 全新项目启动与双 Agent 启动流程修复版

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
2. 在第一台电脑 Clone 仓库，执行 `cp .maestro/local-worker.example.yaml .maestro/local-worker.yaml`，设置本机唯一 `machine_alias`（例如 `dev-machine-a`）。该本地文件已被 `.gitignore` 排除，不得提交。
3. 把 `START_AGENT_1_FIRST_AGENT.md` 完整交给第一台电脑的 Agent CLI。Agent 1 执行文档基线检查、PROJECT_BOOTSTRAP 和 I0.1 Kickoff；将初始化状态、首批任务状态及人工 assignment 提交 PR，由人类项目维护者审核并合并（此时 Agent 2 尚未启动）。
4. 在第二台电脑独立 Clone 仓库，执行同样的本地配置复制，并设置不同 alias（例如 `dev-machine-b`）。
5. 只有当 Agent 1 的 PROJECT_BOOTSTRAP PR 已合并、远程 `project-bootstrap.yaml` 开放 I0.1，且 assignment 明确分配到第二台机器 alias 后，才把 `START_AGENT_2_SECOND_AGENT.md` 交给第二台电脑的 Agent CLI。
6. 两台电脑各自只执行唯一分配任务，使用独立 Clone/Worktree/分支；所有成果通过 PR 合并进入公共默认分支。没有远程 assignment 时，Agent 2 必须等待，不得自行挑任务。

## Agent 唯一入口

根目录 `AGENT_EXECUTION_GUIDE.md`。首次启动提示见：
- `START_AGENT_1_FIRST_AGENT.md`：第一台电脑的 Project Bootstrap Lead / Tech Lead。
- `START_AGENT_2_SECOND_AGENT.md`：第二台电脑的独立 Worker。

## 关键控制文件
- `.maestro/project-bootstrap.yaml`：项目初始化状态与当前开放迭代。
- `.maestro/local-worker.yaml`：每台电脑自己的机器别名配置（本地文件，不提交）；模板为 `.maestro/local-worker.example.yaml`。
- `.maestro/bootstrap-assignments.yaml`：早期人工任务分配。
- `.maestro/collaboration.yaml`：Git-only 协作功能状态；真实 Hosting 验证前保持关闭。
- `tasks/tasks.yaml`：机器可读任务注册表；`readiness=ready` 只表示规格完整，`status=ready` 且迭代开放才可领取。

## I0.1 Spike 规则

I0.1 的试验代码必须隔离到 `spikes/i0.1/<TASK-ID>/`；正式 Monorepo 和生产代码目录由 I1.1 建立。I0.1 的任务依赖与证据要求见 `docs/40_I0.1_技术Spike执行与证据规范.md`。

## 当前工程基线
- 数据库 Schema：1.4.0；Migration：0004_v1_3_to_v1_4.sql。
- ACP：官方 Rust SDK，生产协议稳定 v1；Host 能力必须逐个真实测试。
- 任务目录：128 项任务卡，完整实现契约不等于当前均可领取。
- ACP Host × OS 测试规范：`docs/39_ACP_Host与操作系统兼容性测试规范.md`。
- ACP / Execution Journal / Knowledge 设计：`docs/36`–`docs/38`。

## 文档基线验证

```bash
python tests/test_task_readiness.py
python tests/test_document_contracts.py
python tests/test_doc_encoding.py
python tests/test_i2_contracts.py
python tests/test_project_launch_gates.py
```

I0.1 最终退出门禁运行 `python tests/test_i0_1_evidence.py`。真实 ACP Host、目标 OS、Git Hosting 和 UI E2E 仍需在真实环境执行；文档与本地模拟测试不替代实机验证。
