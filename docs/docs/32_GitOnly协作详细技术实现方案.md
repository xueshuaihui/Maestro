# Git-only 跨机器多 Agent 协作详细技术实现方案

> 本文将 Git 远程仓库作为跨机器协作唯一共享状态，不新增 Coordination Server、PostgreSQL 或任务服务器。具体实现规范见 DOC-029；本文件定义可编码的 CLI/状态结构。

## 1. 组件

仓库工具 `maestro-collab`（Rust CLI）只负责：读取 Plan/Task Spec、校验依赖和范围、读写 `maestro-control` 引用、创建本地分支/Worktree、生成 Completion Report。它不运行常驻服务，不承担 Maestro 产品运行时调度。

## 2. 控制引用

- Git ref：`refs/heads/maestro-control`。
- 控制树：`.maestro/coordination/state.json`、`claims/<task-id>.json`、`resources/<resource-key>.json`、`events/<date>/<event-id>.json`、`leases/<claim-id>.json`。
- 控制分支初始提交由负责人创建；Agent 禁止 force push、删除、rebase 控制历史。
- 所有状态修改在本地临时 index/worktree 构建一个 commit，parent 必须等于 fetch 到的控制 ref SHA；push 普通 fast-forward。Push rejected 表示 CAS 失败，必须 fetch、重读、重新计算，不能 force。

## 3. Claim JSON

```json
{
  "schema_version": 1,
  "claim_id": "uuid",
  "task_id": "TASK-I2.0-001",
  "state": "active",
  "worker": {"machine_alias":"machine-a","agent_runtime":"cursor","run_id":"uuid"},
  "plan_commit": "<sha>",
  "task_spec_sha256": "<sha256>",
  "base_commit": "<remote-default-branch-sha>",
  "fencing_epoch": 3,
  "started_at": "RFC3339 UTC",
  "heartbeat_at": "RFC3339 UTC",
  "lease_expires_at": "RFC3339 UTC",
  "branch": "agent/TASK-I2.0-001/<claim-id>",
  "previous_claim_id": null
}
```

## 4. 原子领取算法

1. `git fetch origin refs/heads/maestro-control`。
2. 读取 Task Spec、依赖状态、资源锁、活动 Claim。
3. 若 Task 不为 ready 或依赖未合并，拒绝。
4. 生成 Claim ID；Epoch = 已知该 Task 最大 Epoch + 1。
5. 在基于当前 control SHA 的临时提交中写入 Claim 和资源锁。
6. `git push origin <candidate>:refs/heads/maestro-control`，不使用 `--force`。
7. 成功即领取成功；non-fast-forward/拒绝即 fetch 重读。最多 8 次，带 50–400ms jitter；超过返回 `E_CAS_CONTENTION`。
8. 网络超时结果未知时先 fetch 检查 Claim ID；若远端存在相同 Claim ID，视为成功；否则重试完整算法。

注意：普通 Git fast-forward push 的 CAS 只有在远端拒绝非快进更新、没有绕过规则的强推权限时成立。托管平台必须通过双客户端实测；未实测时自动 Claim 关闭，使用负责人在仓库中发布的人工分配表。

## 5. 资源锁

`exclusive_resources` 以规范化 key 写入资源记录。Claim 成功事务（即同一个 control commit）同时创建资源占用。释放 Claim 时同一个控制提交将 Claim 标记 released 并删除/释放资源。不得分两次写入。过期不自动释放；接管需维护者批准，Epoch 递增。

## 6. Lease 和人工接管

Git commit timestamp 不是可信租约时钟。heartbeat 只作为 Worker 活动证据；Lease 到期由维护者基于配置的观察时间和 Worker 失联确认。CLI 不可单方面证明另一台机器已停止。Takeover PR/操作需维护者签名/批准，记录旧 Claim、新 Claim、Epoch、最后 Commit 和处置方案。旧 Agent 恢复后任何写操作先 fetch 控制分支；若 Epoch 不匹配立即停止，不得更新任务状态或 PR。

## 7. CLI 命令契约

```text
maestro-collab plan validate [--format json|text]
maestro-collab task list [--ready]
maestro-collab task show <TASK-ID>
maestro-collab claim <TASK-ID> [--machine <alias>]
maestro-collab heartbeat <CLAIM-ID>
maestro-collab preflight <CLAIM-ID>
maestro-collab worktree create <CLAIM-ID> [--path <path>]
maestro-collab checkpoint <CLAIM-ID> [--note <text>]
maestro-collab submit <CLAIM-ID> --head <SHA> --report <PATH>
maestro-collab release <CLAIM-ID> --reason <text>
maestro-collab takeover request <TASK-ID> --previous <CLAIM-ID>
maestro-collab control verify
```

CLI 返回 JSON：`{ok, code, message, data, control_ref_sha, claim_id}`；退出码 0 成功，2 参数错误，3 规范错误，4 依赖未满足，5 已被领取/资源冲突，6 CAS 冲突耗尽，7 远程不可用，8 Claim 失效，9 工作区不安全，10 需要人工审批。

## 8. Preflight

必须校验：远程默认分支 SHA、Plan Commit、Task Spec SHA、依赖 Merge Commit 可达性、Claim Epoch、Claim active、资源锁、当前 Worktree clean、分支名、仓库 remote URL、目标 OS/工具链和 `write_scopes`。任何一项不通过禁止 start/submit。

## 9. PR 门禁

PR 必须携带 Task ID、Claim ID、Epoch、Plan Commit、Task Spec SHA、Base SHA、Head SHA、Completion Report。CI 从控制分支读取当前 Claim，检查 Epoch 仍为有效、任务规格 Hash 未变、依赖已合并、changed files 在 write_scopes 内、exclusive resources 没有冲突、测试命令通过、分支基线符合策略。CI 不信任 PR body 单独提供的值，必须从 Git refs/commits 重算。

## 10. 本地测试

使用两个独立 clone + 一个 bare remote 测试：并发同任务、不同任务、资源冲突、push timeout、CAS 重试、control ref 不可达、旧 Epoch、PR 旧 Base、任务规格变化、脏 Worktree、恢复接管。真实 Git Hosting Profile 未验收前禁止开启 `collaboration_enabled`。
