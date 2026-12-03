# ARC-007 Git 原生跨机器、多 Agent 协作协议

| 属性 | 值 |
|---|---|
| 文档 ID | ARC-007 |
| 文档版本 | 1.0.0 |
| 状态 | Engineering Baseline |
| 适用范围 | Maestro 研发仓库及其多机器 Agent 协作 |
| 关联文档 | ARC-005、PLAN-001、TASK-001、TEST-001、AGENT-001 |

## 1. 目标与非目标

本协议只使用现有 Git 远程仓库、Git 分支/引用、提交历史、Pull/Merge Request、仓库 CI 和受保护分支实现跨机器协作。不新增 Coordination Service、共享数据库、任务服务器、Redis、独立消息队列或网盘锁。

Git 远程仓库是公共协作状态的唯一共享事实来源；本地文件只作为工作副本。协议适用于两台及以上电脑、不同 Agent CLI 和不同操作系统。

非目标：实时协同编辑；在无网络时安全领取新任务；仅靠 Git 对任意 Git Hosting 都提供完全相同的原子锁能力；允许 Agent 自主改变需求、架构或迭代计划。

## 2. 仓库内的协作目录

```text
.maestro/
  README.md                 # 协作入口与权威来源索引
  AGENT_EXECUTION.md        # Agent 强制执行规则（镜像/入口，权威见根目录 AGENT_EXECUTION_GUIDE.md）
  plan/PLAN.md              # 当前研发目标、阶段、迭代与退出条件
  plan/iterations/I1.9.md   # 迭代目标和阶段门
  tasks/tasks.yaml          # 机器可读任务目录
  tasks/cards/<TASK-ID>.md  # 独立任务规格
  coordination/claims/     # Claim 请求与当前认领记录
  coordination/events/     # 认领、释放、接管、完成事件记录
  coordination/policies/   # Git 协作策略
  coordination/locks/      # 资源锁声明（仅用于受控流程）
  schemas/                 # YAML/JSON Schema
```

本次文档包同时保留既有 `tasks/tasks.yaml` 与 `tasks/cards/` 路径，避免破坏原任务引用；实施仓库可按本节目录迁移，但必须通过单一权威路径引用，禁止双份独立维护。

## 3. 权威来源及冲突优先级

1. 已批准并合并到默认分支的 PRD/需求、ADR、领域模型、架构、契约及任务规格是设计权威。
2. `tasks/tasks.yaml` 与对应任务卡定义任务范围、依赖、验收条件；任务状态以默认分支中最新已合并的协作状态文件为准。
3. Git 远程默认分支最新 Commit 是代码集成基线。
4. 本地分支、Agent 对话、未合并 PR、未推送 Commit 均不是公共事实来源。
5. 本协议与产品需求冲突时，不得由 Agent自行选择；必须暂停并提交 ADR/Plan Change Request。

## 4. Claim（任务认领）协议

### 4.1 记录格式

每项任务对应一个唯一 Claim 文件：`.maestro/coordination/claims/<TASK-ID>.yaml`。记录字段：

```yaml
schema_version: 1
task_id: TASK-I1.9-001
claim_id: <uuid>
worker_id: <machine-alias>/<agent-instance>
agent_runtime: <detected-agent-cli>
state: active # active | released | expired | completed | superseded
plan_commit: <full-sha>
task_spec_sha256: <sha256>
base_commit: <full-sha>
branch: agent/<task-id>/<claim-id>
claimed_at_utc: <RFC3339>
heartbeat_at_utc: <RFC3339>
lease_expires_at_utc: <RFC3339>
fencing_epoch: <monotonic-in-repo-counter>
```

注意：上例字段缩进为示意；实际文件必须通过 schema 校验。Claim 不写入 API Key、访问令牌、机器用户名、私有 prompt 或个人隐私。

### 4.2 推荐的原子领取方式

**首选：远程 Git 引用 Compare-And-Swap（CAS）**。在专用协作引用（例如 `refs/heads/maestro-control`）上维护 Claim 注册表。Worker 先 fetch 得到远程引用 SHA `R`，在本地基于 `R` 创建包含 Claim 的提交 `C`，再执行普通 fast-forward push：

```bash
git fetch origin refs/heads/maestro-control
# 基于 fetch 到的远程 SHA 更新 Claim 注册表并提交
# 只允许当远程 ref 仍等于 R 时更新；禁止无条件 force push
git push origin <C>:refs/heads/maestro-control
```

远程 Git 服务端必须执行标准的 fast-forward-only ref 更新：两个 Worker 基于同一旧 tip 创建不同子提交时，服务端只接受先到达的一个；后到者因 non-fast-forward 被拒绝。这是 Git ref 的原子更新竞争，不使用 force push。协作引用必须限制写权限，仅授权 Worker 身份可更新；每次更新必须保留前序提交历史（优先 append-only 事件文件），不得重写已发布审计事件。push 被拒表示状态已被其他 Worker 改变，必须重新 fetch、重新检查任务状态，不能自动覆盖或重试旧快照。

注意：普通 fast-forward push 的并发竞争语义属于 Git 基础能力，但必须确认目标平台对协作引用启用了禁止 force-push、禁止删除、限制写入身份的规则。上线前必须做双客户端并发实验。绝不对 `main` 使用 force push。

### 4.3 兼容回退：PR 认领

若托管平台不支持受控 CAS 引用更新，则采用 Claim PR：每个 Worker 基于最新默认分支创建 Claim PR，修改同一个任务 Claim 状态文件；Claim PR 必须通过最新基线检查和串行 Merge Queue（或由单一维护者串行合并）。只有 Claim PR 已合并到协作状态分支后，任务才算领取成功。普通 PR 创建、评论“我领取了”、本地修改 Claim 文件均不构成领取成功。

若平台没有 Merge Queue/串行合并能力，则只能由明确指定的单一维护者按顺序确认和合并 Claim PR。此模式有人工协调成本，不得宣称具备全自动原子领取。

### 4.4 禁止的伪锁

以下方式不能作为跨机器互斥锁：共享 Markdown 文件但不做 CAS；网盘/同步盘文件锁；本地 SQLite；仅凭 `git pull` 后看到任务未领取；在聊天里声明领取；单纯创建不同名称的任务分支；GitHub/GitLab Issue label 的无条件读改写。

## 5. 租约、心跳与失联

Git 本身没有可信的实时服务器时钟和后台 Lease 服务。租约由 Claim 记录中的 UTC 时间表达，并由 Worker 定期提交心跳更新。建议初始值：心跳间隔 2 分钟，租约有效期 10 分钟；长时间运行命令期间仍须独立心跳，不能依赖 Agent 自己定时输出。

租约到期只表示可发起接管，不自动证明原 Worker 已停止。接管必须：

1. fetch 最新协作引用和默认分支；
2. 检查 Claim 最新心跳和到期时间；
3. 在 Claim 记录中提交 `expired`/`superseded` 事件；
4. 使用新的 `claim_id` 和递增 `fencing_epoch` 建立新 Claim；
5. 新 Claim 成功写入远程后，旧 Worker 的提交不得直接合并；
6. 检查旧分支、未合并 PR 和已推送 Commit，人工或新 Worker 决定 cherry-pick、重做或保留。

Git-only 方案无法在 Worker 失联后远程强制终止其本地进程。因此旧 Worker 恢复时必须在任何 push/PR/merge 前 fetch 并检查 Claim：发现 Claim ID 或 epoch 已变化，立即停止写入并报告。受保护分支和 Merge Gate 必须拒绝旧 Claim 的 PR。

若 Worker 离线或无法更新心跳，不得声称租约仍有效；不得离线领取新任务。可以在本地保存工作，但重新联网后必须先验证 Claim 和基线。

## 6. Worker 身份

`worker_id` 是机器别名与 Agent 实例的组合，不是 Employee Profile，也不代表永久绑定某个 CLI。Agent Runtime 在每次任务执行时记录。不要提交硬件序列号、真实用户名或访问凭证。凭证通过 Git Hosting 的个人/机器人账号和操作系统安全存储管理。

## 7. 开工前 Preflight（强制）

每次新领任务、恢复任务、创建 PR 和请求合并之前执行：

```bash
git fetch --prune origin
git status --short
git rev-parse origin/main
git rev-parse HEAD
```

必须核验：

- 工作区干净；已有未提交改动先记录并由用户决定，不得自动 stash/reset；
- Claim 在远程最新协作状态中仍为 active，Claim ID/epoch 与本机一致；
- 任务规格 Hash 与领取时一致；若规格变化，暂停并请求重新确认；
- 当前任务分支起点与 Claim 的 `base_commit` 一致；
- 依赖任务已在默认分支合并且验收完成；
- 默认分支最新 SHA 已获取；新任务必须从最新默认分支创建分支；恢复任务必须检查是否需要 rebase；
- 不得将未合并 PR 的代码作为依赖完成证明。

Preflight 失败时任务状态为 blocked，不允许开始写代码。

## 8. 分支、Worktree 与并行开发

- 集成分支（默认 `main`）必须开启保护，禁止 Agent 直接 push。
- 每个 Claim 创建独立分支：`agent/<TASK-ID>/<CLAIM-ID>`。
- 同一电脑多个 Agent 必须使用独立 Git Worktree；不同电脑各自 clone，不共享网络 Worktree。
- 默认从最新 `origin/main` 创建新任务分支；任务卡指定的依赖 commit 必须已在 main 可达。
- 任务卡必须声明 `write_scopes` 和 `exclusive_resources`。写范围重叠或资源相同的任务默认串行；只有经 Tech Lead 批准并记录 ADR/任务卡后才可并行。
- 不得在同一分支上让两个 Worker 同时写入；不得把一个 Claim 分支交给另一台机器继续使用，接管时必须新建 Claim 分支并显式 cherry-pick。

## 9. 代码最新版本与合并

代码“最新”定义为远程默认分支在本次 Preflight 时返回的 Commit SHA，而不是本地 `main`、上次启动时的 SHA 或某 Agent 的分支 HEAD。

PR/MR 必须包含 Task ID、Claim ID、Plan Commit、Task Spec Hash、Base Commit、Head Commit、测试摘要和影响文件清单。合并门禁：

1. PR 源分支仍对应有效 Claim；
2. 任务规格未发生不兼容变化；
3. 所有依赖已合并；
4. 目标分支是当前受保护默认分支；
5. PR 已更新到最新默认分支（rebase/merge）；
6. 冲突已解决；
7. 相关测试在更新后的代码上重新通过；
8. 必需 Review 和 CI 全部通过；
9. 通过 Merge Queue 或串行合并；
10. 合并后记录 Merge Commit，并更新 Claim 为 completed。

如果合并队列在 CI 之后又改变了目标分支，必须由平台重新运行合并前检查/CI，或由人工串行确认。禁止以“刚刚测试过”作为绕过最新基线检查的理由。

## 10. 任务计划与设计一致性

任务拆分必须追踪到需求 ID、PRD 章节、设计文档、架构/ADR、契约、测试 ID 和验收标准。任务卡不得独立创造新的产品行为。任何影响需求范围、用户流程、领域模型、API/IPC、数据 Schema、安全边界、UI 交互或验收条件的偏差，必须先提交 Plan Change Request / ADR，更新关联文档并合并后才能继续。

计划发布时记录 `plan_commit` 和各任务 `task_spec_sha256`。任务执行期间如果上游 PRD/ADR/契约发生变化，Agent 必须判断是否影响本任务；无法证明不影响时暂停，不能按旧计划继续。

## 11. Git-only 方案的能力边界

| 能力 | Git-only 可否实现 | 约束 |
|---|---|---|
| 公共计划和任务定义 | 可以 | 合并到默认分支才生效 |
| 任务互斥领取 | 有条件 | CAS ref 或 Claim PR + 串行合并；必须验证目标平台能力 |
| 任务历史审计 | 可以 | append-only 协作事件和 Git 历史 |
| 失联检测 | 部分 | 心跳时间 + 人工/CI 检查；没有常驻服务就不是实时监控 |
| 旧 Worker 强制 fencing | 部分 | 本地无法远程终止；通过 Claim epoch、PR 门禁和受保护分支拒绝旧结果 |
| 最新代码基线 | 可以 | 每阶段 fetch + SHA 校验 + PR 最新基线门禁 |
| 离线安全领取 | 不可以 | 离线只能保存本地工作，不能领取/续租/合并 |
| 实时执行状态面板 | 不在本协议范围 | 可查看 Git PR/提交/CI；不建设独立状态服务 |

## 12. 最低验收

必须在目标 Git Hosting 上实测：双机并发领取同一任务只有一个成功；CAS 失败不会覆盖对方；Claim 过期接管后旧 epoch 的 PR 被拒；默认分支变化后旧基线 PR 必须更新并重测；依赖未合并时任务不可领取；无权限 Worker 不能更新协作引用或合并 main；审计记录可从 Git 历史重建。
