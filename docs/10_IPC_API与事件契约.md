# API-001 IPC、API 与事件契约

| 属性 | 值 |
|---|---|
| 文档 ID | API-001 |
| 文档版本 | 1.3.0 |
| 状态 | Engineering Baseline |
| 责任角色 | 技术负责人 / Daemon 负责人 |
| 适用产品版本 | Maestro V1.0 |
| 最后更新 | 2026-12-02 |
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


## V1.4.0 契约规模
当前契约包含 139 个 IPC Commands、60 个 Event Types、232 个 JSON Schema `$defs`。新增 `executionLog.*`、`projectArtifact.*`、`projectIssue.*`、`projectDecision.*`、`knowledge.*`、`contextPack.*`。以 YAML 声明和 `ipc.schema.json` 为权威，Rust DTO/TS 类型必须由其生成或通过契约测试校验。
