# ARC-007 Git 原生跨机器、多 Agent 协作协议

| 属性 | 值 |
|---|---|
| 文档 ID | ARC-007 |
| 文档版本 | 1.1.0 |
| 状态 | Engineering Baseline |
| 适用范围 | Maestro 研发仓库及其多机器 Agent 协作 |
| 关联文档 | ARC-005、PLAN-001、TASK-001、TEST-001、AGENT-001、DOC-041、DOC-045 |

## 1. 目标与非目标

本协议只使用现有 Git 远程仓库、Git 分支/引用、提交历史、Pull/Merge Request、仓库 CI 和受保护分支实现跨机器协作。不新增 Coordination Service、共享数据库、任务服务器、Redis、独立消息队列或网盘锁。

Git 远程默认分支 `main` 是所有机器共享状态的唯一事实来源；任务状态以 `docs/tasks/tasks.yaml` 为准。领取和完成状态只在 `main` 上生效，不再使用独立 `maestro-control` 引用或第二份 Claim 注册表。详细状态机、CAS、Main State Update PR、Lease、完成闭环和测试要求见 DOC-045。

非目标：实时协同编辑；在无网络时安全领取新任务；仅靠 Git 对任意 Git Hosting 都提供完全相同的原子锁能力；允许 Agent 自主改变需求、架构或迭代计划。

## 2. 仓库内的协作目录

```text
.maestro/
  README.md
  AGENT_EXECUTION_GUIDE.md
  project-bootstrap.yaml
  collaboration.yaml
  bootstrap-assignments.yaml
  schemas/
    task-claim.schema.json
  coordination/
    events/                 # 可选审计事件，不得成为第二权威状态
    policies/
  local-worker.yaml         # 本机私有文件，Git ignored

docs/tasks/
  tasks.yaml                # 唯一权威任务清单、状态与 Claim/Completion 元数据
  cards/<TASK-ID>.md

docs/iterations/
  <ITERATION>-orchestration-session.md  # Run Ledger 镜像与执行证据
```

不得在 `.maestro/coordination/` 下创建第二套可独立修改的 active Claim 注册表。审计事件/心跳镜像只能补充证据，不能覆盖 `docs/tasks/tasks.yaml` 中 `origin/main` 的状态。

## 3. 权威来源及冲突优先级

1. 已批准并合并到 `main` 的 PRD/需求、ADR、领域模型、架构、契约及任务规格是设计权威。
2. `origin/main:docs/tasks/tasks.yaml` 是任务唯一清单、生命周期状态和 Claim/Completion 的权威。
3. `origin/main` 最新 Commit 是代码集成基线；依赖只有在对应 Merge Commit 从 `origin/main` 可达时才算完成。
4. 任务池是机器授权范围，不是锁；Run Ledger、Agent 对话、本地 YAML、未合并 PR 和未推送 Commit 均不是公共领取状态。
5. 本协议与产品需求冲突时，不得由 Agent 自行选择；必须暂停并提交 ADR/Plan Change Request。

## 4. 任务领取和完成

### 4.1 总规则

- 只能领取本机 task_pool 范围内的 Task，且所有 Task ID 必须经全局唯一性 Validator 验证。
- `docs/tasks/tasks.yaml` 中任务必须已由负责人完成 DoR 并处于 `status: ready`；`readiness: ready` 本身不代表可领取。
- Claim 必须先把任务状态改为 `claimed`，将该状态通过 CAS 或串行主分支状态更新 PR 合入远程 `main`，再创建功能分支。
- 任务实现、CR、QA、端测均在功能分支上完成。功能 PR 不允许改 `docs/tasks/tasks.yaml` 的状态/Claim/Completion。
- 功能代码合入 `main` 并确认 Merge SHA 可达后，才在 `main` 把任务状态更新为 `completed`。远程完成状态确认后，当前 Controller 才能领取下一个任务。
- 每个 Controller 同时最多一个未完成父任务；不同 Controller 可以并行领取不同任务。同一 Task 永远最多一个有效 Claim 和一个活动 Implementer。

### 4.2 main fast-forward-only CAS

首选方法是在最新 `origin/main` 基线上仅修改 `docs/tasks/tasks.yaml`，将 Task 从 ready 改为 claimed，提交后执行普通 fast-forward-only push 到 `refs/heads/main`。两个 Worker 基于同一 main tip 创建竞争提交时，远端只接受一个；non-fast-forward 一方必须 fetch、重读 Task 状态并放弃旧提交。不得 force push。

成功后再次 fetch，并核验远程状态中的 `claim_id`、`claim_epoch`、Owner、Claim commit 可达性。确认前不得创建 feature branch。网络超时要通过 fetch 判定是否已成功；远程不可达时停止。

直接 CAS 仅在目标 Git Hosting 可安全授权专用 task-state writer、且服务端/受控 App 能保证更新仅限合法任务状态文件时启用。不得简单让所有 Agent 绕过 main 保护。

### 4.3 Main State Update PR 回退

如 main 不允许直接状态更新，可提交只修改 `docs/tasks/tasks.yaml` 的 Main State Update PR。它不是功能分支，也不等于领取成功。PR 必须串行经过 Merge Queue 或单一维护者；只有 PR 已合并至 main 且远程 `status=claimed` 得到确认后，才可创建功能分支。未合并/排队/被拒绝 PR 都不构成 Claim。

### 4.4 完成门禁

任务功能 PR 合并后先确认 Merge SHA 已进入 main，再从最新 main 更新目标任务为 completed，附 PR URL、Merge SHA、verified Head SHA、完成时间和证据链接；完成状态也必须推送/合并到 main 并二次 fetch 确认。只有远程状态为 completed，才允许当前 Controller 领取下一项。

## 5. 租约、心跳与失联

Lease 初始建议：心跳间隔 120 秒，TTL 600 秒。心跳更新必须绑定当前 Claim ID/Epoch，并遵守 main 的串行状态更新。Lease 到期只允许发起接管检查，不自动释放或自动授予新 Owner。接管必须经维护者批准、在 main 记录 superseded 和新 Epoch，并拒绝旧 Epoch 的后续 push/PR/merge。

Worker 离线时不得领取、续租、释放、接管、合并或标记完成；可保留本地工作，但联网后必须先验证远端 Claim 与 main 基线。

## 6. Worker 身份

`worker_id` 是机器别名与 Agent 实例的组合，不是 Employee Profile，也不代表永久绑定某个 CLI。Agent Runtime 在每次任务执行时记录。不要提交硬件序列号、真实用户名或访问凭证。凭证通过 Git Hosting 的个人/机器人账号和操作系统安全存储管理。

## 7. Preflight

每次领取、恢复、push、创建 PR、请求合并和完成状态更新之前执行：

```bash
git fetch --prune origin
git status --short
git rev-parse origin/main
git rev-parse HEAD
```

必须核验工作区干净、Claim ID/Epoch 仍与 `origin/main:docs/tasks/tasks.yaml` 一致、Task Spec Hash 未变化、依赖 Merge Commit 可达、Feature Branch 基于允许的 main 基线且当前 Controller 没有另一个未完成父任务。Preflight 失败时任务转为 Blocked，不得写代码/提交/合并。

## 8. 分支、Worktree 与代码合并

- `main` 受保护，禁止 force push、删除和普通 Agent 直接推送功能代码。
- 领取状态只在 main 的任务状态更新提交/PR 中落地；未确认 Claim 前不创建功能分支。
- 每个 Claim 创建独立功能分支：`feature/<TASK-ID>/<claim-id>`。
- 每个可写 Subagent 独立 Git Worktree；不同电脑各自 Clone，不共享网络 Worktree。
- 任务卡必须声明 `write_scopes` 和 `exclusive_resources`；写范围重叠或资源相同的任务默认串行。
- PR 必须包含 Task ID、Claim ID/Epoch、Task Spec Hash、Base/Head SHA、测试摘要和证据；不允许修改任务状态权威文件。
- 所有 CR/QA/Client/E2E Gate 必须针对精确 PR Head SHA；Head 变化后全部旧证据失效并重跑完整必需验证矩阵。
- 合并后验证 Merge SHA，再在 main 状态更新为 completed；状态确认后才可领取下一个任务。

## 9. Git-only 方案的能力边界

| 能力 | Git-only 可否实现 | 约束 |
|---|---|---|
| 公共计划和任务定义 | 可以 | 合并到 main 才生效 |
| 任务状态唯一性 | 可以 | `docs/tasks/tasks.yaml` + main 历史 |
| 任务互斥领取 | 有条件 | main fast-forward CAS 或 Main State Update PR + 串行合并；目标平台必须实测 |
| 多机不同任务并行 | 可以 | main 状态变更串行落地；每 Controller 最多一个 active Task |
| 任务完成门禁 | 可以 | 合并 SHA 可达 + main status=completed |
| 任务历史审计 | 可以 | main Git 历史与 Run Ledger |
| 失联检测 | 部分 | 心跳/Lease + 人工批准；没有常驻服务就不是实时监控 |
| 旧 Worker 强制 fencing | 部分 | 本地无法远程终止；epoch、保护分支和 PR 门禁拒绝旧结果 |
| 离线安全领取 | 不可以 | 离线不能 claim/heartbeat/complete |
| 实时执行状态面板 | 不在本协议范围 | 查看 Git PR/提交/CI；不建设独立状态服务 |

## 10. 最低验收

必须在目标 Git Hosting 实测：同一任务并发 Claim 仅一个成功；失败者不创建功能分支；不同任务并发 Claim 不互相覆盖；当前 Controller 未 completed 前不能 Claim 下一项；功能 PR 未合并/完成状态未进入 main 时不得推进；旧 Epoch PR 被拒；默认分支更新后旧基线 PR 必须更新并重测；依赖未合并不可领取；任务状态更新权限与代码合并权限隔离；审计记录可从 Git 历史重建。

## 11. V1.9.0 task_pool 与 Subagent 分工补充

`.maestro/bootstrap-assignments.yaml` 保留 `task_id` 兼容字段，增加 `task_pool[]`、`controller_role` 和 `max_parallel_subagents`。`task_pool` 中所有 Task ID 必须全局唯一归属一台机器；主 Agent 只能在池内扫描，但是否已领取必须读取远程 `main` 中的任务状态。池内任务只有在当前 Iteration Active、状态 ready、依赖 Merge Commit 可达且测试环境具备时才能领取。

两层协作必须区分：
- **跨机器 Orchestrator**：通过 main 中的任务状态、PR、Commit、CI、Run Ledger 协调；不共享本地 Session/Worktree。
- **机器内 Subagent**：由各自 Orchestrator 通过 Native Subagent 或独立 Agent CLI 子进程创建；每个可写子 Agent 拥有自己的 Session 和 Worktree。

跨池依赖可以存在，但下游只有在上游 Merge Commit 已进入 main 后才能开始。下游任务 Claim 仍须单独更新 `docs/tasks/tasks.yaml` 并确认远程 main 状态为 claimed。

## 12. 迁移注记（PROC-001 v1.2，2026-12）：单机拓扑与事件账本协作方向（additive）

> 本节为 additive 补充，第 1–11 节 Git-only 协作协议与第 3 节冲突优先级保持不变；`.maestro/collaboration.yaml` 的 `task_state_path` 仍为 `docs/tasks/tasks.yaml`，当前权威仍是 `origin/main:docs/tasks/tasks.yaml`。细则见 [PROC-001 v1.2](46_任务事务成本优化与快速推进方案.md) §0.1/§3.1/§7。

- **单机拓扑**：第二台机器于 2026-12-14 退役，池合并为一条 assignment；并发由本机 `workstations` 个工位（默认 2）承担，各工位写范围两两不相交、独立 worktree；跨机协作退化为同机工位协作，故障用同机冷启动 + `scripts/resume.py` 恢复。临时借用机器顶岗不算常备第二台机器。
- **事件账本协作方向（EVENT 模式）**：PROC-001 方案 D 以追加式事件文件（`op ∈ {claim, pcr, complete, release, takeover}`）承载状态事务，push 到 `refs/heads/state`，由 `state_validate` 校验后 bot FF 到 `main`；事件在 `origin/main` 可达即生效。`docs/tasks/tasks.yaml` 降级为生成视图（带 `# GENERATED` 头），人不再手编状态字段。事件链不变量（序号连续、`base_sha` 祖先校验、单任务单活动 epoch、complete 的 merge SHA 可达、投影一致）由校验器与守卫测试保证。
- **影子期边界**：上述事件账本仅为迁移方向描述，不改变第 3 节的权威来源与冲突优先级，也不启用第二权威状态；同一任务不得混用新旧链路，以 `tasks.yaml` 是否带 `# GENERATED` 头判定当前模式。未切换前，协作仍按第 1–11 节通过 main 状态提交与 PR 完成。

