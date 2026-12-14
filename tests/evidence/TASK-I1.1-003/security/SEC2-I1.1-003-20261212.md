# SEC2-I1.1-003 — 独立安全复核（G-SEC, round 2）

| 属性 | 值 |
|---|---|
| review_id | SEC2-I1.1-003-20261212 |
| task_id | TASK-I1.1-003 |
| worktree | `/Users/xuesh/www/Maestro-worktrees/TASK-I1.1-003` |
| reviewed_head_sha | `bea36c891332f2d82ed8714343da7941ebdec11d`（PR #83 head） |
| 旧报告 | `SEC-I1.1-003-20261212.md` 基于旧 head，已失效，不作为本轮依据 |
| 方法 | 只读源码/契约/diff 静态审查；未修改源码、未提交、未合并 |
| 结论 | **FAIL** —— 新 `InstanceLock` 的 stale 恢复与 release 存在可导致锁被抢占/双daemon 的 TOCTOU |

## 1. 逐项结论

| 检查项 | 结论 | 依据 |
|---|---|---|
| 锁路径固定在 runtime_dir | PASS | `src-tauri/crates/maestro-daemon/src/supervisor.rs:34-37`, `:257-259`；生产 runtime_dir 来自 per-user app data：`src-tauri/desktop/src/lib.rs:444-450` |
| 首次获取 `create_new` 原子性 | PASS | `supervisor.rs:425`, `:479`；无锁时两个进程争用仅一个成功 |
| 文件 mode/ownership | PASS_WITH_LOW_RESIDUAL | `supervisor.rs:425`, `:479` 未显式设置 0600/ACL，权限继承 umask、owner 为 daemon 进程用户；锁不含 secret，目录为 per-user，风险低 |
| 锁/错误/日志无 token/secret | PASS | `supervisor.rs:226-238`, `:39-48`, `:698-704`；`src-tauri/desktop/src/daemon.rs:141-145`, `:202-206` 只记录固定 code/cid/instance_id；测试 `supervisor.rs:2684-2687`、`src-tauri/desktop/tests/supervisor_live.rs:239` 验证锁无 token |
| corrupt/stale fail closed | FAIL（stale 恢复部分） | corrupt/缺字段/schema 不符拒绝：`supervisor.rs:305-345`, `:2817-2834`；但 stale 恢复路径存在抢占，见 SEC2-01 |
| tombstone 恢复不可被劫持 | **FAIL** | `supervisor.rs:428-489`，见 SEC2-01 |
| release 仅 owner instance_id+pid、不删他人锁 | **FAIL（原子性）** | 逻辑校验存在 `supervisor.rs:596-607`，但 check→unlink 非原子，见 SEC2-02 |
| 无 TOCTOU 可产生两个 daemon | **FAIL** | SEC2-01/02/03 |
| shutdown 仅两种契约模式且幂等 | PASS | `supervisor.rs:97-121`, `:1315-1372`；`src-tauri/desktop/src/daemon.rs:658-736`, `:435-439` |
| JSON 深度/超时有界 | PASS_WITH_LOW_RESIDUAL | `supervisor.rs:50-51`, `:1471-1478`, `:919-953`；新增 lock 读取仍无字节上限：`supervisor.rs:332`, `:538` |
| 无新依赖/unsafe | PASS | `maestro-daemon/Cargo.toml`、`maestro-application/Cargo.toml` `[dependencies]` 为空；diff 无 `unsafe` |
| CI/guard/contract 未削弱；AC/scenario 未变 | PASS | `.github/`、`contracts/`、`Cargo.lock` 零 diff；`docs/tasks/tasks.yaml:1413-1441` AC/场景逐字未改，仅 status/write_scopes/claim 元数据变化 |

## 2. 发现

| ID | 级别 | 位置 | 发现 | 处置 |
|---|---|---|---|---|
| SEC2-01 | **HIGH** | `supervisor.rs:428-489` | stale 恢复先读旧记录与 publication，随后无条件 `fs::rename(path, tombstone)`，未在 rename 前/后复核路径仍是“已验证的旧记录”。A、B 同时看到 stale lock：A rename 旧锁并 create_new 新锁；B 的 rename 若发生在 A 创建新锁之后，会把 A 的新锁移入 tombstone，再由 B `create_new` 成功。B 的 `create_new` 不能证明 A 从未持有该路径。若 B 在 A 完成 bind/publish/initial refresh 后抢占，A 会继续服务到下一次心跳 refresh 失败，出现两个存活 daemon。现有单赢测试是串行场景：`supervisor.rs:2773-2787`。 | 阻断，FAIL |
| SEC2-02 | **HIGH** | `supervisor.rs:594-608` | `release` 先 `read_lock` 校验 `instance_id`+`pid`，再按路径 `fs::remove_file`。check 与 unlink 之间若锁文件被 SEC2-01 式抢占替换，旧 owner 会删除新 owner 的锁（或第三方锁），使已被抢占的 daemon 失去锁而仍存活，并允许后续 contender 获取。 | 阻断，FAIL |
| SEC2-03 | **MEDIUM** | `supervisor.rs:425-499`；`src-tauri/desktop/src/daemon.rs:719-724`, `:435-439`；`src-tauri/desktop/src/client.rs:332-334` | `acquire` 在 `create_new` 直接成功时不交叉检查现存 publication；同时 graceful/force shutdown 是先 release 再等 80ms 退出，force 清理 publication 后重启可在旧进程退出前 create_new 成功并发布，形成有界双进程窗口。 | 需修复/重新取证 |
| SEC2-04 | LOW | `supervisor.rs:425`, `:479`；`src-tauri/desktop/src/lib.rs:444-450` | 锁文件未显式设置最小权限；依赖 per-user runtime dir 与 umask。锁无 secret，跨用户提权面低，但缺少明确的 mode/owner 固化证据。 | 非阻断残留 |
| SEC2-05 | LOW | `supervisor.rs:332`, `:538` | `read_lock`/`refresh` 使用无字节上限的 `read_to_string`；JSON 深度有界但恶意膨胀的本地锁文件仍可造成内存/时间消耗。 | 非阻断残留 |
| SEC2-06 | INFO | `supervisor.rs:707-716`, `:1020-1034` | 轮次 1 既有低风险残留仍在：非法 cid 原样回显；daemon JSON-RPC `message` 原样进入错误。新锁路径未新增 token/secret 泄漏，但历史脱敏边界未收紧。 | 记录 |
| SEC2-07 | INFO | `supervisor.rs:347-349` | `heartbeat_ms` 只做 `saturating_sub`，未来时间戳不会被判 stale；同用户篡改可造成永久 fail-closed DoS，但不会导致伪健康或双 daemon。 | 记录 |

## 3. PASS 项摘要

- 固定路径、初始 `create_new` 原子性、锁内容最小字段与脱敏均成立；`instance_id`/`pid` 仅在 refresh/release 做身份校验。
- corrupt lock/publication/schema/identity mismatch 均 fail closed，不伪造健康状态。
- shutdown 仅 `graceful|force_after_confirmation`，daemon 与 policy 双重拒绝其他模式；同 idempotency_key/memo 阻止二次 exit。
- JSON 深度上限 32、loopback 800ms 超时、无新 registry 依赖、无 unsafe、无 CI/guard/contract 放宽、AC/客户端场景未变。

## 4. 结论

新 head 上的跨进程锁修复了“无锁时两进程同时启动”的原 BLOCKER，但 stale 恢复和 release 的 check/act 非原子，构成可被并发 recoverer 利用的 TOCTOU，且 shutdown/force 重启存在双进程窗口；这直接违反 AC-01 与“tombstone recovery cannot be hijacked / no TOCTOU that could create two daemons”的安全要求。

**Verdict: FAIL**
