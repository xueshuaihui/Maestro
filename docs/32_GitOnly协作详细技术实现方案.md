# Git-only 跨机器多 Agent 协作详细技术实现方案

> Git 远程 `main` 是跨机器唯一共享状态；不新增 Coordination Server、PostgreSQL 或任务服务器。任务状态的唯一权威位置是 `docs/tasks/tasks.yaml`。流程规范见 DOC-029 和 DOC-045。

## 1. 组件边界

仓库工具 `maestro-collab`（如后续确有必要再实现）只负责读取 Plan/Task Spec、校验依赖/任务池/状态、执行 main 状态更新 CAS、创建功能分支/Worktree 和生成 Completion Report。它不运行常驻服务，不承担 Maestro 产品运行时调度。当前文档包不要求先开发此 CLI 才能按 Git 协议人工实测流程。

## 2. 主分支状态结构

- 唯一 ref：`refs/heads/main`。
- 唯一任务状态文件：`docs/tasks/tasks.yaml`。
- 每个 Task 记录生命周期 `status`，领取成功写入 `claimed` 和 `claim` 对象；完成时写入 `completed` 和 `completion` 对象。
- Run Ledger 记录 Claim commit SHA、完成状态 commit SHA、分支、PR、Head SHA、Merge SHA、每个 Gate 的证据链接；Ledger 不替代任务状态。
- 不保留 `refs/heads/maestro-control` 或第二份可写 Claim Registry。

### Claim 对象

```yaml
claim:
  claim_id: "<uuid>"
  claim_epoch: 1
  owner_machine: dev-machine-a
  owner_controller: project_orchestrator
  agent_runtime: cursor-cli
  claimed_at_utc: "<RFC3339 UTC>"
  heartbeat_at_utc: "<RFC3339 UTC>"
  lease_expires_at_utc: "<RFC3339 UTC>"
  base_sha: "<main SHA before Claim commit>"
  task_spec_sha256: "<sha256>"
```

### Completion 对象

```yaml
completion:
  pull_request_url: "<merged PR URL>"
  merge_commit_sha: "<full SHA reachable from origin/main>"
  verified_head_sha: "<fully verified PR Head SHA>"
  completed_at_utc: "<RFC3339 UTC>"
  evidence_refs: ["<CR>", "<QA>", "<Client Operation>"]
```

## 3. Claim 原子更新

### 3.1 Preflight

1. `git fetch --prune origin`。
2. 确认 `main` 工作区干净并与 `origin/main` 一致；不自动 reset/stash。
3. 校验 Task 在本机 task_pool 内、全局 Task ID 唯一、状态 ready、readiness ready、Iteration Active、依赖 Merge SHA 可达。
4. 校验当前 Controller 没有其他未完成 Claim。
5. 计算任务规格 Hash，生成 Claim ID 和递增 Epoch。

### 3.2 Fast-Forward CAS

```bash
git fetch origin main
git switch main
git pull --ff-only origin main
# 仅把 docs/tasks/tasks.yaml 目标任务更新为 status: claimed + claim 元数据
git diff --check
git diff -- docs/tasks/tasks.yaml
git add docs/tasks/tasks.yaml
git commit -m "chore(tasks): claim <TASK-ID>"
git push origin HEAD:refs/heads/main
git fetch origin main
# 再次读取 origin/main:docs/tasks/tasks.yaml，匹配 claim_id/epoch/owner/status
```

两个 Worker 从同一个 main SHA 派生状态提交时，远端只接受一个 fast-forward 更新。失败方不得创建功能分支或重用旧提交，必须 fetch、读取远端新状态、重选 Task。Push 超时时必须先检查 claim_id 是否已经在远端 main 中，不可直接重试旧提交。

直接 main CAS 仅在目标 Git Hosting 可安全授权 `task-state-writer` 且能强制校验提交只改变合法任务状态文件时启用。普通 Agent 不得获得可直接推送功能代码的 main bypass。

### 3.3 Protected Main 回退

如主分支不允许直接状态更新，使用 Main State Update PR（仅修改 `docs/tasks/tasks.yaml`）和串行 Merge Queue/单一维护者审核。PR 合并前必须针对最新 main 重算 readiness、现有状态、Owner active Claim 和依赖。PR 未合并时任务仍是 ready，不能创建功能分支。只有合并到 main 并再次 fetch 确认 claimed 后，才算 Claim 成功。

## 4. 功能分支创建门禁

```bash
# 此步骤必须发生在远程 main 已确认 claimed 之后
git fetch origin main
git switch -c feature/<TASK-ID>/<claim-id> origin/main
```

功能分支从含 Claim commit 的 main SHA 创建；开始前再次检查 Claim ID/Epoch。功能 PR 不得修改 `docs/tasks/tasks.yaml` 状态字段。PR 的 Task ID、Claim ID/Epoch、Spec Hash、Base SHA、Head SHA 与测试证据必须可核验。

## 5. 完成状态更新

1. 所有验证 Gate 通过后由 Integration/Release Subagent 受控合并功能 PR。
2. fetch 并确认 Merge SHA 已从 origin/main 可达。
3. 从最新 main 更新 `docs/tasks/tasks.yaml`：status 从 claimed 改为 completed，保留 claim 并写 completion 元数据。
4. 通过 main CAS 或 Main State Update PR 将 completed 状态同步至远程 main。
5. 再次 fetch 确认状态、Claim ID/Epoch、Merge SHA 与证据引用匹配。
6. 清理已合并功能分支/自有干净 Worktree，更新 Run Ledger。
7. 只有完成状态 commit SHA 可从 origin/main 到达后，当前 Controller 才能 Claim 下一项。

若完成状态提交遇到 main 并发变化，重新 fetch 并确认当前 Claim 未被接管、Merge SHA 仍可达，再基于最新 main 重新提交；不能覆盖其他 Task 的更新。

## 6. 状态更新权限与主分支保护

- main 禁止 force push 和删除；普通 Agent/Implementer 不得直接 push 功能代码。
- 直接 CAS 由专用 task-state-writer 身份执行，且必须由服务器端策略或可信 Git App 确认变更仅限允许的 tasks 状态字段。
- 无法做到路径级限制时强制采用 Main State Update PR + 串行 Merge Queue，不通过放宽所有 Agent 的分支保护解决。
- 功能 PR 正常经过 CR/QA/真实客户端/适用 E2E Gate 和 main merge queue。

## 7. Lease、接管和 Epoch

心跳建议 120 秒、TTL 600 秒；更新必须绑定当前 Claim ID/Epoch 并基于最新 main。TTL 到期不是自动释放。维护者确认旧 Worker/子 Agent/PR 状态并批准后，在 main 记录旧 Claim superseded、新 Claim ID 和递增 Epoch。CI/PR Gate 必须读取当前 main Claim，拒绝旧 Epoch 的提交。

主动释放必须将任务在 main 更新回 ready 并记录原因；远程 main 确认前其他 Worker 不得领取。离线不允许领取、心跳、释放、接管和完成状态更新。

## 8. CLI 命令契约（规划）

```text
maestro-collab plan validate [--format json|text]
maestro-collab task list [--ready] [--mine]
maestro-collab task show <TASK-ID>
maestro-collab claim <TASK-ID> [--machine <alias>]
maestro-collab heartbeat <CLAIM-ID>
maestro-collab preflight <CLAIM-ID>
maestro-collab worktree create <CLAIM-ID> [--path <path>]
maestro-collab checkpoint <CLAIM-ID> [--note <text>]
maestro-collab submit <CLAIM-ID> --head <SHA> --report <PATH>
maestro-collab complete <CLAIM-ID> --merge <SHA> --report <PATH>
maestro-collab release <CLAIM-ID> --reason <text>
maestro-collab takeover request <TASK-ID> --previous <CLAIM-ID>
maestro-collab main-state verify
```

CLI 返回 JSON 必须包含 `{ok, code, message, data, main_sha, claim_id}`；不得以本地状态提交成功代替远程 main 确认。

## 9. 本地与真实平台测试

本地测试使用两个独立 clone + bare remote 验证 main fast-forward 竞争、Claim/Completed 状态重读和不同 Task 状态合并不覆盖。还要覆盖 stale Epoch、网络超时、重复请求、离线、Task Spec Hash 变化、资源冲突和任务池重复 ID。

必须另在真实目标 Git Hosting 上测 task-state-writer 路径限制、main protection、Main State Update PR 串行策略、Merge Queue、双机并发 Claim、功能分支 PR Gate 和旧 Epoch 拒绝。Bare remote 测试只证明 Git fast-forward 行为，不证明 GitHub/GitLab 等托管平台的权限规则已经配置正确。真实 Git Hosting Profile 未验收前禁止开启 `collaboration_enabled`。
