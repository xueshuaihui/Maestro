# API-001 IPC、API 与事件契约

| 属性 | 值 |
|---|---|
| 文档 ID | API-001 |
| 文档版本 | 1.4.0 |
| 状态 | Engineering Baseline |
| 责任角色 | 技术负责人 / Daemon 负责人 |
| 适用产品版本 | Maestro V1.0 |
| 最后更新 | 2026-12-15 |
| 权威机器契约 | `contracts/commands.yaml`、`contracts/events.yaml`、`contracts/ipc.schema.json` |

## 1. 契约权威与生成规则
`commands.yaml` 是命令方法、读写属性、幂等要求和参数/结果 Schema 引用的唯一权威；`events.yaml` 是事件类型、聚合对象和 Payload Schema 的唯一权威；`ipc.schema.json` 是消息包络和字段结构的唯一权威。实现代码和前端类型必须从这些契约生成或在 CI 中验证，不允许自行发明同名不同义字段。

## 2. Command Envelope
```json
{"jsonrpc":"2.0","id":"req_01J...","method":"task.start","params":{"node_task_id":"nt_...","assignment_id":"asg_...","idempotency_key":"start:nt:asg:1"}}
```
所有请求使用 JSON-RPC 2.0。读命令不要求 idempotency key；有副作用的命令必须携带 `idempotency_key`。资源更新还必须携带 `expected_version` 或 `expected_revision`，缺失时拒绝更新。幂等表应保存 request hash、最终响应、状态和有效期；同 key 不同请求体返回 `IDEMPOTENCY_CONFLICT`。

## 3. Event Envelope
```json
{"event_id":"evt_...","cursor":105,"event_type":"task.state.changed","aggregate_type":"node_task","aggregate_id":"nt_...","correlation_id":"run_...","causation_id":"evt_prev","source":"workflow_runtime","occurred_at":"2026-12-02T10:00:00Z","payload":{"previous_state":"ready","state":"running"}}
```
事件是已提交事实的追加记录；`cursor` 在本地数据库范围内严格递增。UI 断线后先调用 `event.replay` 补拉，再订阅实时事件。重复事件按 `event_id` 去重，乱序事件按 cursor 排序；禁止把 prompt 原文、凭证、私有推理或未授权文件正文写入事件。

## 4. 命令范围与页面覆盖
命令完整清单见 `commands.yaml`（读请求与写请求的幂等规则逐条声明）。契约覆盖 System、Agent Client Catalog/CLI Registry（`agentClient.list/get` 查询所有桌面应用、IDE 扩展和本地端点；`cli.list` 仅返回可执行 CLI）、Project/Repository、Role/Employee/Team/Workflow、Work Item/Execution Plan/Run、Iteration/Development Task/Claim、Node Task/Assignment/Attempt、Employee Session/Host Binding、Scheduler/Lease、Workspace/Integration、Artifact/Handoff、Defect/Rework、Approval、Permission Resolution、Notification Inbox/Preferences、Event 和 Diagnostics。页面到确切命令/事件的映射见 `docs/03_信息架构与页面交互规格.md` 第 12.3 节。

## 5. 错误分类
标准错误字段：`code`、`message`、`details`、`retryable`、`correlation_id`。稳定错误码至少包括 `VALIDATION_FAILED`、`NOT_FOUND`、`VERSION_CONFLICT`、`CLI_NOT_FOUND`、`CLI_UNHEALTHY`、`AUTH_REQUIRED`、`CAPABILITY_UNSUPPORTED`、`EMPLOYEE_BUSY`、`WORKSPACE_BUSY`、`WORKTREE_FAILED`、`ASSIGNMENT_LOCKED`、`SESSION_RESUME_UNSUPPORTED`、`DISPATCH_UNKNOWN`、`DEFECT_TARGET_REQUIRED`、`REWORK_LIMIT_REACHED`、`STATE_TRANSITION_INVALID`、`PERMISSION_DENIED`、`DAEMON_UNAVAILABLE`、`IDEMPOTENCY_CONFLICT`、`CURSOR_EXPIRED`、`RESOURCE_BUSY`、`PERMISSION_REQUEST_EXPIRED`、`WORKFLOW_RUN_CANCELLING`。

## 6. 幂等、事务与外部动作
Command 幂等仅保证 Maestro 本地命令不重复提交，不等于 Host Prompt exactly-once。跨进程的 CLI 启动、Prompt、Git Worktree、Merge 等操作通过 Outbox/Operation Record；未知完成状态必须标记 unknown/dispatch_unknown，由 Reconciliation 查询或人工处置，不盲目重放。

## 7. 会话与事件查询契约
会话、Binding、Attempt、Assignment、Workflow Run、Node Task、Iteration、Handoff、Defect、Rework Cycle、Workspace/Integration 均提供 list/get 查询，以便所有详情页面通过正式 IPC 取数。Session 及 Lease 的状态变化通过独立事件广播；查询接口支持按 Project、Work Item、Employee、Run、Node Task 和 State 过滤，并使用 cursor pagination。

## 8. 版本兼容
Handshake 协商 Maestro IPC contract version。新增可选字段向后兼容；required 字段或语义变更提升 major。CI 必须运行 JSON Schema meta-validation、命令/事件 ref 完整性、示例 fixture、客户端生成类型编译、兼容性 golden tests。


## 9. 通知契约
`notification.list`、`notification.get` 和 `notification.unreadCount` 为只读命令；`notification.markRead`、`notification.dismiss`、`notification.updatePreferences` 为写命令，必须带 idempotency_key；偏好更新还必须提供 expected_version 进行乐观并发控制。通知列表采用 cursor pagination，写命令通过 ID 列表或 category + expected_version 修改。

`notification.created`、`notification.state.changed`、`notification.preferences.changed` 是通知领域事件；它们不得被误当作审批/权限/任务状态事件。标记已读或关闭通知不会调用 `approval.decide`、`permission.resolve` 或 `task.transition`。

## V1.4.0 IPC 扩展
新增 `executionLog.*`、`projectArtifact.*`、`projectIssue.*`、`projectDecision.*`、`knowledge.*`、`contextPack.*` 命令组及对应事件。机器字段只以 commands.yaml/events.yaml/ipc.schema.json 为准。


## V1.5.0 IPC 扩展：DB 诊断命令（TASK-I1.1-016）

契约版本 additive-only 升至 **1.5.0**，新增四个命令，既有 method/字段/事件零删除、零改名、零重排：

- `db.getStatus`（只读，无参数）：返回真实探测的 `db_state`（`NOT_INITIALIZED` / `READY` / `MIGRATION_REQUIRED` / `UNSTARTABLE` / `ERROR`）、`schema_version`、`latest_schema_version`、`database_file`、`unstartable`、`backup_dir`、`backup_count`、`applied_migrations`、`waived_migrations`、`backups`、`idempotency_scope`，以及失败注入 scratch 库的 `injection` 状态。任何字段都来自真实文件/真实数据库查询，不允许硬编码或由 UI 推导。
- `db.migrate`（mutating）：对主库执行 `TASK-I1.1-005` 的真实 `MigrationRunner`；`failure_injection` 只允许 `none` 或 `broken_initial`，后者固定作用于 app data 下 `diagnostics/failure-injection.db`，主库绝不作注入目标。
- `db.backup`（mutating）：调用真实 `BackupStore::create`，返回 `backup_id`、`snapshot_path`、`snapshot_bytes` 与 `snapshot_sha256`。
- `db.restore`（mutating，唯一破坏性命令）：`confirm` 为 JSON Schema `const: true` 的服务端硬约束；必须绑定 `backup_id` 与 `expected_version`（须等于该备份 metadata 的 `schema_version`）；`TASK-I1.1-005` 会在恢复前自动生成 pre-restore 快照；每次执行都写 `correlation_id` 审计行。

幂等：三个 mutating 命令强制 `idempotency_key`，复用 `contracts/schema.sql` 的 `command_idempotency` 表，键命名空间为 `{method}|{target_scope}|{client_key}`；同键同请求体重放原结果并标 `replayed: true`（日志 `outcome=idempotent_replay` 使用新 `correlation_id`），同键异请求体返回 `IDEMPOTENCY_CONFLICT`。首次迁移前该表尚不存在，此时 `db.migrate` 的幂等仅在 daemon 进程内生效并以 `idempotency_scope=session_only` 明确标注（禁止在建库前预建该表，否则破坏 005 的 fresh-database 判定）；首次成功迁移后自动切换为持久表。

错误码：DB 层沿用 `TASK-I1.1-005` 的 13 个稳定码（`DB_OPEN_FAILED`、`DB_PRAGMA_FAILED`、`DB_MIGRATION_MANIFEST_INVALID`、`DB_MIGRATION_CHECKSUM_MISMATCH`、`DB_MIGRATION_FAILED`、`DB_MIGRATION_POSTCHECK_FAILED`、`DB_LOCK_POISONED`、`DB_BACKUP_FAILED`、`DB_BACKUP_NOT_FOUND`、`DB_BACKUP_ALREADY_EXISTS`、`DB_RESTORE_VERSION_MISMATCH`、`DB_RESTORE_FAILED`、`DB_UNSTARTABLE`）；命令层显式使用既有稳定码 `IDEMPOTENCY_CONFLICT` / `DAEMON_UNAVAILABLE` / `IPC_INVALID_ARGUMENT`，并可能透出既有的 `IPC_ERROR`（如 005 结果无法序列化/解析）与 `RESOURCE_BUSY`（并发 mutating DB 操作），均为既有码，不新增 Error 字段。事件零新增：AC-03 的审计由 `correlation_id` + stdout 日志承担。

## V1.6.0 事件重放与 Event/Outbox 诊断（TASK-I1.1-006）

契约版本保持 **1.6.0**：不新增 method、不新增 event type、不改任何 `$defs`、不新增 migration。本次只把 `contracts/commands.yaml` / `contracts/ipc.schema.json` 中**早已声明**的 `event.replay` 真正实现，并在既有 `additionalProperties: true` 的 `SystemStatus` 上补充三个只读诊断字段。

- `event.replay`（只读，`$defs/EventReplay`）：`after_cursor`（整数，≥0）与 `limit`（整数，1..1000）为必填；服务端把 `limit` 夹到 `min(limit, 50)`，返回 `$defs/EventPage`（仅 `events` 与 `next_cursor`）。`events` 每行是 `$defs/EventEnvelope`（`additionalProperties: false`，不出现 undeclared 字段），`cursor` 严格递增，`next_cursor` 等于本页最后一条的 cursor；空页时 `next_cursor = after_cursor`。`event_id` 为确定性 `evt-<sha256>`：`(event_type, aggregate_type, aggregate_id, previous_state, state)` 的定长前缀预镜像，不含 `correlation_id` / `causation_id` / `heartbeat_seq` / `occurred_at` 等易变字段，因此同一事实重放必然得到同一 id。
- 命令面 7 → 8：`event.replay` 进入 Tauri `AppManifest`、`capabilities/system-ipc.json`、`permissions/system-ipc.toml`（`allow-event-replay`）、`permissions/autogenerated/event.replay.toml` 与 `generate_handler!` 五处，并保持"恰好相等、非子集"的 ABI 断言与第九条命令负例。`event.subscribe` 仍**未实现**，任何能力文件都不得授予它。
- `system.getStatus` 的**只读诊断扩展**（三个字段，均 `Option`，缺省即不序列化）：`event_cursor`（整数，当前最大 cursor）、`last_append`（`{event_id, outcome, cursor}`，`outcome ∈ inserted | duplicate | skipped`）、`outbox`（最多 10 行，每行仅 `{outbox_id, action, state, attempts, lease_owner_present, delivered_at}`，不含 payload、错误文本或租约持有者字符串）。
- Outbox 沿用 `contracts/schema.sql` 的七态机（`pending` / `processing` / `delivered` / `dispatch_unknown` / `retry_wait` / `dead_letter` / `cancelled`）与"健康尝试每行至多一次"规则：入队即由产出实例持租（`attempts = 0`），仅当 `lease_owner <> 当前实例` 或租约过期时后继实例才可认领（判据本身不含 `attempts`：认领者在认领与结算之间崩溃留下的 `processing/attempts > 0` 行同样被后继实例回收，不得永久滞留）；未注册 action 只落一个 `dispatch_unknown` 终态并在同一事务内写**恰好一个** `outbox.dispatch.unknown` 事件。启动期回收在首个请求 tick 前完成，shutdown 不排空 outbox，因此"重启后回收 + unknown 只出现一次"是真实可观察行为，而非演练。

**正式化欠账（1.7.0 未做，计划 1.7.1 就地补齐）**：上面三个 `SystemStatus` 扩展字段目前仅靠 `additionalProperties: true` 合法，`ipc.schema.json` 里没有它们的显式 `properties` 定义。1.7.1 应在 `$defs/SystemStatus`（或新的 `$defs/StatusDiagnostics`）中把它们**原样**声明为可选只读字段，形状与刻度不得变化：`event_cursor: integer ≥ 0`、`last_append: {event_id: Id, outcome: enum[inserted, duplicate, skipped], cursor: integer ≥ 0}`、`outbox: array ≤ 10 of {outbox_id: string, action: string, state: enum[七态], attempts: integer ≥ 0, lease_owner_present: boolean, delivered_at: string|null}`。在补齐之前，Rust `SystemStatus` / `client::Health` 与前端 `SystemStatusView` 是这三者的唯一类型化描述，双方解析器都必须对错误类型 fail closed，不得默认填充。补齐属于纯 additive 的 schema 声明，不构成 method/event/migration 变更。

## V1.7.0 资产废弃与节点跳过（PROC-002 用例驱动补契约）

契约版本 additive-only 升至 **1.7.0**：新增 3 个命令、1 个事件、3 个 `$defs`，既有 method / 字段 / 事件零删除、零改名、零重排。这一轮的依据不是新需求，而是**用例库反向暴露的契约空洞**：`docs/03` §13.2 / §13.3 / §13.4 把 `deprecated` 与 `skipped` 画进了状态机，但 `commands.yaml` 里没有任何命令能走到那两个状态（TC-130 / TC-131 因此只能全红）。按「用例先行、契约后补」，这次补的是那三条边本身。

- `team.deprecate` / `workflow.deprecate`（mutating，`$defs/DeprecateAsset` → `$defs/Asset`）：`draft → published → deprecated` 的出口。`superseded_by_version_id` 显式记录替代版本（无替代时为 `null`，不靠「最新版就是替代」这种推断）；`expected_version` 是乐观并发闸门，与「基于同版本发布 v2」并发时必有一方收到 `VERSION_CONFLICT`，不允许出现同一版本既 `published` 又 `deprecated`。`deprecated` 是终态，没有回到 `published` 的边，也不允许原地编辑；废弃只改变「新建需求时还能不能选它」，不改写任何已生成的 Work Item 快照、不打断在跑的 Run、不级联取消。
- `task.skip`（mutating，`$defs/TaskSkip` → `$defs/OperationResult`）：Node Task 的 `skipped` 分支，`skipped_by ∈ {dependency_failed, condition_not_met}` 把「为什么跳过」变成机器可判的枚举而不是自由文本。它与 `task.cancel` 的分工是硬的：`skip` 由调度器在上游失败后推导，`cancel` 只表达人工意图；两者是两个终态，对已 `skipped` 的节点执行取消必须被拒绝而不是静默成功。被跳过的节点不产生 Assignment、不产生 Attempt、不建员工会话，汇总里与失败分开计数。
- `asset.version.deprecated`（`aggregate_type: asset_version`，payload 7 字段全 required）：`previous_status` / `status` / `reason` / `superseded_by_version_id` 都在 payload 内，库列表因此可以只靠事件刷新，不需要回读整张资产表。

`task.skip` **不进任何页面映射行**：它没有按钮，和 `executionLog.append` 同属系统级命令，`scripts/case_lint.py` 的 `NO_PAGE_COMMANDS` 显式登记。这条决定本身也是这次的一项修正——把系统级命令硬塞一个页面按钮，会让规格看起来完整、实际上多出一个没人会点的控件。

三个命令都**尚未实现**（Tauri 能力表里没有它们，`event.subscribe` 同此先例）。契约先行的意义是让 TC-130 / TC-131 有明确的方法名可断言，实现轮不需要再发明命名。

## V1.4.0 / V1.5.0 / V1.7.0 契约规模

当前契约包含 146 个 IPC Commands、61 个 Event Types、243 个 JSON Schema `$defs`。其中 V1.4.0 新增 `executionLog.*`、`projectArtifact.*`、`projectIssue.*`、`projectDecision.*`、`knowledge.*`、`contextPack.*`；V1.5.0 新增 `db.getStatus` / `db.migrate` / `db.backup` / `db.restore` 四个命令及 8 个 request/result `$defs`（232 → 240）；V1.7.0 新增 `team.deprecate` / `workflow.deprecate` / `task.skip` 三个命令、`asset.version.deprecated` 一个事件及 3 个 `$defs`（240 → 243）。以 YAML 声明和 `ipc.schema.json` 为权威，Rust DTO/TS 类型必须由其生成或通过契约测试校验。

## M1 D3 additive 可选字段：`execution.dispatchPrompt.mode`（契约保持 1.7.0）

契约版本保持 **1.7.0**，不新增 method、不新增 event、不新增 `$defs`（commands=148、events=62、`$defs`=246 不变），仅在 `$defs/ExecutionDispatchRequest` 追加可选字段 `mode: enum["sync","async"]`（缺省 `sync`，`additionalProperties: false` 其余不变）：

- `sync`（缺省）：既有冻结语义——同步执行 ACP，返回终态 `WorkflowRun`（`completed`）或可读错误；`failed` 幂等重放被拒并提示换新 key。
- `async`：先在同一事务落库 `workflow_runs`（`created`→`running`）+ `execution_streams` + `created`/`running` 事件 + 看板 `running`，把幂等行以 `processing` 保存 accepted `WorkflowRun(state=running, run_no)` 快照后**立即返回**该快照；ACP 调用与终态（`completed`/`failed` 日志、run 终态事件、看板 accepted/draft、幂等终态）在 daemon 后台线程完成，结果通过既有 `workflowRun.list` / `executionLog.list` 查询。
- 幂等：`async` 在途同 key 重放返回同一 accepted 快照（不新建 run、不重复调用 ACP）；完成后同 key 返回终态结果；后台失败后同 key 重放按既有规则被拒（新 key 重试为新轮次）。
- 兼容性：所有既有请求不传 `mode` 时行为逐字节等价于同步契约；属于纯可选字段的 additive 扩展。

## M1 D4 additive 可选字段：`WorkflowRun.started_at` / `ended_at`（契约保持 1.7.0）

契约版本保持 **1.7.0**，不新增 method、event、`$defs`（commands=148、events=62、`$defs`=246 不变），仅在 `$defs/WorkflowRun.properties` 追加两个可选、可空字段（required 仍为 `workflow_run_id`/`work_item_id`/`state`/`run_no`，`additionalProperties: false` 不变）：

- `started_at`: `string | null`（可选）——直接读自持久表 `workflow_runs.started_at`（RFC3339 UTC，秒精度），执行开始前缺省/null。
- `ended_at`: `string | null`（可选）——直接读自持久表 `workflow_runs.ended_at`，运行中缺省/null，终态（completed/failed）后为实际结束时间。

`workflowRun.list` 与 `execution.dispatchPrompt`（含 `async` 接受快照 / `completed` 重放）均返回这两个字段；旧客户端忽略即可，旧持久化响应缺省字段时客户端必须容忍。前端据此派生耗时（`ended_at - started_at`）并展示终态/耗时/错误与状态、事件筛选，不在服务端合成时间或新增 `duration_ms` 字段。

## V1.12.0 内置工作流（S2-I）

契约版本 **1.12.0**（additive-only）：新增 `builtinWorkflow.list`（只读，`ListRequest` → `BuiltinWorkflowList`）与 `builtinWorkflow.adopt`（mutating，`BuiltinWorkflowAdoptRequest` → `BuiltinWorkflowAdoptResult`，`idempotency_key` 必填），新增 4 个 `$defs`。规模：**156 IPC Commands / 62 Event Types / 262 JSON Schema `$defs`**。`workflow.updateDraft` 与 `workflow.deprecate` 已从「仅声明」补齐为真实 IPC 命令：内置工作流定义在 `publish` / `updateDraft` / `deprecate` 均于 `begin_persistent` 前只读拒绝且不占幂等键；`deprecate` 仅允许 published 版本并发出既有 `asset.version.deprecated` 事件。

**S2-A 并发与命名约束（契约版本与计数不变：1.12.0 / 156 / 62 / 262）**：`builtinWorkflow.adopt` 与 `workflow.updateDraft` 改名在保存时校验工作流名称跨全部 `workflow_definitions` 唯一；冲突在 `begin_persistent` 之前以 `IPC_INVALID_ARGUMENT`（`a workflow with this name already exists`）拒绝且不占幂等键（重放已成功采纳自身仍返回存储结果）。同一守护进程内的 `builtinWorkflow.adopt` / `workflow.updateDraft` / `workflow.publish` / `workflow.deprecate` 串行执行（守护进程由跨进程实例锁唯一持有数据库），使乐观前置校验与写入原子：并发同名采纳仅一条成功，并发同幂等键不同请求体一条成功一条 `IDEMPOTENCY_CONFLICT`，并发同 `expected_version` 更新一条成功一条 `VERSION_CONFLICT`，同一草稿并发发布仅一条成功且只落一条 `asset.version.published`。
