# PCR-I1.1-005-001 — A′ 依赖反转、005 池迁移与写范围扩容（D3）

| 字段 | 记录 |
|---|---|
| PCR ID | `PCR-I1.1-005-001` |
| 任务 | `TASK-I1.1-005`（主）/ `TASK-I1.1-016`（关联） |
| 决策级别 | **D3（计划/契约/授权变更）** |
| 提出 | WorkBuddy 编排会话（016 开工前 DoR 检查，2026-12-08 22:40 GMT+8） |
| 审批人 | 项目维护者（同一会话两轮裁定：「批准 A′：005 先行」→「那就调整任务」） |
| 审批结论 | **批准**：走 016 卡末段预埋的 A′ 出口，反转 005/016 执行顺序，并授权 005 迁入机 B 池 |
| 状态 | `APPROVED` / `APPLIED` |

## 1. 触发：016 与 005 互为前置

016 卡要求"从真实客户端 Diagnostics 触发空库创建/migration 升级/备份/恢复并可见真实 IPC 回包"，
但实测基线**没有任何 SQLite 执行层**：

| 检查 | 实测 | 证据 |
|---|---|---|
| SQLite 驱动依赖 | 零命中 | `src-tauri/Cargo.lock` 无 `rusqlite` / `libsqlite3-sys` / `sqlx` / `diesel` |
| SQLite 连接代码 | 零命中 | `git grep "Connection::open\|SqliteConnection" -- src-tauri/` 为空 |
| `maestro-infrastructure` 现状 | 仅 migration **清单校验** | `src/lib.rs` 文件头注明"执行 SQL 与 V1.1→V1.2 数据升级归 TASK-I1.1-005" |
| daemon 的 `db_state` | 硬编码 | `src-tauri/desktop/src/daemon.rs` `"db_state": "NOT_CONFIGURED"` |
| 005 的依赖 | 含 016 | `tasks.yaml`：005.depends_on = [001, 016] |

016 卡明文禁止用桩伪造 DB 语义（DOC-44 §3.3），且末段已预埋出口：

> 若 016 无法在不实现 DB 核心的情况下通过真实客户端门，须回报维护者改用 A′
> （016 依赖 005 且 005 获临时 DoR 例外），不得静默降级或放宽 DOC-44。

单纯调换顺序也解不开：005 的强制客户端门（`CLIENT-TASK-I1.1-005-01/02`）入口写的是
"功能页面或开发诊断页"，同样依赖 016 交付的 GUI。**两者互为前置，必须由 A′ 显式打破。**

## 2. 已批准变更

| 项 | 变更前 | 变更后 |
|---|---|---|
| `005.depends_on` | `[TASK-I1.1-001, TASK-I1.1-016]` | `[TASK-I1.1-001]` |
| `016.depends_on` | `[TASK-I1.1-015]` | `[TASK-I1.1-015, TASK-I1.1-005]` |
| 005 所属池 | `dev-machine-a` | `dev-machine-b` |
| 005 `write_scopes` | 4 条 | 9 条 |
| 016 `write_scopes` | 7 条 | 10 条 |

**005 追加的 5 条**（逐条必要性，不改就无法交付）：

1. **`src-tauri/crates/maestro-infrastructure/Cargo.toml`**：`[dependencies]` 当前为空。
   没有 `rusqlite` 就没有 SQLite 执行能力，AC-01 的"空库创建/升级/备份恢复"不可能真实发生。
2. **`src-tauri/crates/maestro-infrastructure/src/lib.rs`**：现有模块只导出 migration 清单校验
   （`MigrationEntry` / `MigrationManifest`）。新增 `sqlite` 子模块必须在 `lib.rs` 声明 `pub mod`，
   否则 `src/sqlite/` 下的代码不被编译。
3. **`src-tauri/Cargo.toml`**：`[workspace.dependencies]` 为空且注释明写"D-K7 baseline 零三方依赖，
   真实依赖由 002 及后续任务各自引入"。`rusqlite` 的版本约束落在这里，避免各 crate 版本漂移。
4. **`src-tauri/Cargo.lock`**：引入新依赖必然改写 lock；不纳入范围则构建产物不可复现。
5. **`docs/`**：三个硬依赖都在这里——(a) 本任务的六类 Gate 证据；
   (b) `docs/iterations/i1.1/TASK-I1.1-001/cargo-lock.sha256`，`scripts/ci_plan_sync.py` 校验它等于
   `src-tauri/Cargo.lock` 的摘要，005 一改 lock 该值必 stale，不更新则 CI `documentation guards` 直接红；
   (c) `docs/SHA256SUMS.txt` 的对应条目重算。

**016 追加的 3 条**（同样是"不改就无法交付"）：

1. **`src/src/app/`**：`App.tsx` 是唯一持有 `IpcClient` 并实现全部 handler 的地方
   （`client.getStatus` / `client.getVersion` / `client.shutdown` 均在此）。002 已 Gate 冻结
   "页面只接收快照、不自己发 IPC"的分层，四个 DB 命令必须在这里接线，不能塞进 `DiagnosticsPage`。
2. **`src/src/ipc.test.ts`**：第 36–38 行断言 `ALLOWED_COMMANDS` **恰好**是三条命令。
   四个 DB 命令一放行该断言必然失败；它正是"命令白名单不得漂移"的守护，必须改成十条而不是删掉。
3. **`docs/`**：同 005，用于证据与 `SHA256SUMS.txt` 重算。

## 3. 执行顺序与客户端门口径（本次 A′ 的核心）

原计划（D3 `DB-I1.1-005-001`）是"016 先做通道与 GUI，005 再做 DB"。A′ 反转为：

| 阶段 | 任务 | 交付 | 客户端门 |
|---|---|---|---|
| 1 | **005** | 真实 DB 核心：migration runner、备份/恢复、事务封装、`schema_version` | **暂缓**（记 `DEFERRED_TO_016`，不是 PASS） |
| 2 | **016** | 契约 1.5.0、四条 DB 命令、三处放行、Diagnostics GUI | 016 的 Head SHA 上跑通 |
| 3 | 005 回填 | 用阶段 2 的真实客户端证据补 005 的 G-CLIENT | 与阶段 2 同一 Head SHA |

**为什么这是合规的而不是放水：**

- 005 的 DB 语义在阶段 1 由 **cargo 级真实测试**覆盖（真建库、真跑 `migrations/*.sql`、
  真备份文件、失败迁移断言不留半可用状态）——不是桩，是对同一份生产代码的真实执行。
- 005 缺的只是"从 GUI 触发"这一段链路，而该链路的唯一合规提供者是 016。
- 阶段 3 要求 005 与 016 的证据指向**同一个 Head SHA**，且 005 的 G-CLIENT 由独立
  `client_operation_verifier` 执行、逐条对账 005 的两条冻结场景（`CLIENT-TASK-I1.1-005-01/02`），
  不能借用 016 的结论。
- 005 的 G-CLIENT 在阶段 1 记为 **`DEFERRED`，不是 `PASS`**：证据文件必须逐字写
  `gate_status: DEFERRED_TO_TASK-I1.1-016` 与未执行的场景 ID，禁止写成 PASS、禁止留空。
- 阶段 3 回填时，若 005 的任一场景 FAIL，**005 的 `completed` 必须撤销并回到 `claimed`**，
  按 DOC-44 的修复闭环在新 Head SHA 上重跑，不得以"016 已通过"替代。

**为什么 005 必须先完成而不能停在 claimed（此条为 claim 时补充的修正）**：DOC-045 规定
"一个 Controller 同时最多一个未完成父任务"。若让 005 停在 `claimed` 等 016，机 B 就再也
claim 不了 016——那才是真正的死锁。故 A′ 的实际顺序是：005 交付并完成（G-CLIENT 标
DEFERRED）→ 016 claim → 016 交付并完成 → 005 的 G-CLIENT 在 016 的 Head SHA 上回填。

**残余风险 R-1（计划层，A′ 授权范围内）**：005 的 `completed` 在证据齐备前就已存在。这不构成"以代码合并
替代验收"，因为 G-CLIENT 被显式标为 DEFERRED 并带强制回填义务；但确实是 DOC-44 的一条例外，
由维护者批准 A′ 时一并授权。缓解：回填失败即撤销 005 的 completed。

**残余风险 R-2**：005 的核心语义验证提前于 GUI 链路，若 016 的 IPC seam 设计不当，
005 的 DB 代码可能需要在阶段 2 返工。缓解：016 卡的 implementation_steps 已要求
"handler 与 005 sqlite 实现之间保持稳定的 IPC 契约 seam"；阶段 1 按 method 语义设计
（`getStatus` / `migrate` / `backup` / `restore`）而非按 UI 控件设计。

**残余风险 R-3**：005/016 串行意味着本会话连续持有两个父子任务。DOC-045 允许
"一个 Controller 同时最多一个未完成父任务"，故 005 完成后才 claim 016，不并发。

## 4. 同批修复的基线缺陷（与本 PCR 无关但必须先修）

| 缺陷 | 说明 | 修复 |
|---|---|---|
| `leases_released_at_utc` 漂移 | 该字段不在 `.maestro/schemas/task-claim.schema.json`（`claim` 段 `additionalProperties: false`），由 014 / 015 两次状态 PR 引入；`test_main_branch_claim_protocol.py` 因此在 main 上直接 FAIL | 删除该字段；014 同时补回被误删的必需字段 `lease_expires_at_utc`（取自 claim 提交 `d7d4084` 的原值 `2026-12-07T16:52:00Z`） |
| 该守卫不在 CI | `ci.yml` 只跑 6 个 python 守卫，`test_main_branch_claim_protocol.py` 不在其中——所以红了两次无人发现 | 把同一份 claim schema 校验串进 CI 已跑的 `tests/test_task_readiness.py`；不改 workflow（token 无 `workflow` scope） |

## 5. 影响

- **契约**：零变更。本 PCR 只动任务定义、池授权与守卫，`contracts/` 无 diff。
- **实现**：无。005 的 DB 代码、016 的契约与 GUI 均在各自主分支实现。
- **可逆性**：完全可逆。回退即恢复 `depends_on`、池归属与 4 条写范围；无数据迁移。
- **容量记账**：A 池 42→34 SP，B 池 36→44 SP（005 的 8 SP 迁移）。
