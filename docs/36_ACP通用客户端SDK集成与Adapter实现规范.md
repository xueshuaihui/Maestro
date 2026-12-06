# ACP 通用客户端 SDK 集成与 Adapter 实现规范

**文档 ID：** DOC-036  
**版本：** 1.0.0  
**状态：** Implementation Baseline（SDK 版本由 Cargo.lock 固定）

## 1. 选型结论

Maestro Rust Adapter 层直接依赖 ACP 官方 Rust SDK：

```toml
[dependencies]
agent-client-protocol = { version = "=5.6.1", features = ["process"] }
```

版本号是本次文档核对时 docs.rs 显示的 crate 版本；实际仓库必须由 `Cargo.lock` 固定解析结果，禁止浮动依赖。升级时单独提交 ADR、SDK Release Notes、ACP Schema Diff、Host Compatibility Matrix 和全量 Adapter 回归。

官方 SDK 仓库：`https://github.com/agentclientprotocol/rust-sdk`；API：`https://docs.rs/agent-client-protocol/5.6.1/agent_client_protocol/`。

SDK 职责：ACP Client/Agent/Proxy 角色类型、版本化协议 Schema、JSON-RPC 请求/响应、连接/Session API、处理器与传输抽象。Maestro 不再手写 ACP JSON-RPC framing、消息 ID、请求路由和协议 Schema。

SDK 不负责：发现本机任意 Agent、判断某 CLI 是否 ACP 兼容、登录授权、进程沙箱、工作目录隔离、业务 Employee/Task/Workflow、Maestro 事件持久化、私有 Host 扩展适配。

## 2. 协议版本策略

- 首发生产协议固定 ACP v1 stable：使用 `agent_client_protocol::Client.v1()` 与 `v1::schema` 类型。
- ACP v2 当前 SDK 标记为 `unstable_protocol_v2`，其 API 允许 minor release 改动；V1.0 不启用该 feature，不将 v2 能力写入生产 Capability Snapshot。
- v2 仅允许独立 Spike/fixture，必须通过 ADR 决定后再启用 feature；Cargo.lock、SDK crate、schema release 和 Agent 实测版本均需固定。
- 每个连接记录 `protocol_version`、`sdk_version`、`agent_reported_version`、`capability_snapshot_json`。
- initialize 协商结果与本地 SDK 支持版本不一致时，连接失败并记录 `protocol_version_mismatch`，不得静默降级到未测试协议。

## 3. Cargo feature 与传输

- `process`：当 SDK 的 `AcpAgent`/`AcpAgentConfig` 满足进程生命周期需求时启用；Maestro 仍需外层 ProcessSupervisor 管理 PID、退出、超时、资源和权限。
- `stdio`：主要用于 SDK 自身作为 ACP Agent 时的 Stdio 服务端，不因使用客户端而盲目启用。
- `schemars`：只有确实需要从 SDK 类型生成 JSON Schema 时启用；本项目 IPC Schema 仍以仓库 `contracts/ipc.schema.json` 为权威，不让 ACP Schema 混入 IPC。
- 禁止直接依赖 `agent-client-protocol-schema`，通过 ACP SDK 导出的 `v1::schema` 和通用 `schema` 类型使用协议类型。
- stdio 中 stdout 只允许 ACP JSON-RPC 帧；Agent 诊断日志从 stderr 收集。stdout 污染必须判定为协议错误。

## 4. Adapter 分层

```text
crates/maestro-adapters/
  src/
    lib.rs
    acp/
      mod.rs
      sdk_client.rs          # SDK 包装，不重复实现协议
      v1_connection.rs       # 稳定 v1 连接生命周期
      event_mapper.rs        # ACP typed message -> Maestro ActivityEvent
      permission_bridge.rs   # ACP permission request -> Maestro Approval
      session_bridge.rs     # ACP session create/prompt/cancel/resume
      capability_mapper.rs  # ACP initialize capabilities -> snapshot
    host/
      process_supervisor.rs
      stdio_transport.rs
      host_profile.rs
    providers/
      dsh.rs
      cursor.rs
      doubao_cli.rs
      generic_acp.rs
    native/
      mod.rs                 # 不支持 ACP 的厂商专用适配器
    fixtures/
```

领域层只依赖 `AgentRuntimePort` trait，不依赖 ACP SDK 类型。SDK 类型不得越过 `maestro-adapters::acp` 模块边界进入 Domain、Workflow、UI 或 SQLite Repository。

## 5. Port / Adapter 契约

```rust
use async_trait::async_trait;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RuntimeDescriptor {
    pub installation_id: String,
    pub fingerprint: String,
    pub adapter_id: String,
    pub adapter_version: String,
    pub protocol: String,
    pub protocol_version: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StartSessionInput {
    pub cwd: String,
    pub mcp_servers: Vec<McpServerDescriptor>,
    pub permission_mode: String,
    pub metadata: serde_json::Value,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PromptInput {
    pub session_id: String,
    pub blocks: Vec<PromptBlock>,
    pub idempotency_key: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum RuntimeCommand {
    StartSession(StartSessionInput),
    Prompt(PromptInput),
    Cancel { session_id: String },
    Close { session_id: String },
    Resume { session_id: String, cwd: String },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum RuntimeEvent {
    SessionState { session_id: String, state: String },
    MessageChunk { session_id: String, message_id: String, text: String, final_chunk: bool },
    ToolActivity { session_id: String, tool_call_id: String, title: String, status: String, safe_metadata: serde_json::Value },
    PermissionRequested { session_id: String, request_id: String, tool: String, safe_arguments: serde_json::Value },
    UsageUpdated { session_id: String, usage: serde_json::Value },
    RuntimeError { session_id: Option<String>, code: String, message: String, retryable: bool },
}

#[async_trait]
pub trait AgentRuntimePort: Send + Sync {
    async fn probe(&self) -> Result<RuntimeDescriptor, AdapterError>;
    async fn start_session(&self, input: StartSessionInput) -> Result<RuntimeSession, AdapterError>;
    async fn prompt(&self, input: PromptInput) -> Result<(), AdapterError>;
    async fn cancel(&self, session_id: &str) -> Result<(), AdapterError>;
    async fn close(&self, session_id: &str) -> Result<(), AdapterError>;
    async fn resume(&self, session_id: &str, cwd: &str) -> Result<RuntimeSession, AdapterError>;
}
```

注：以上是 Maestro 自有 Port 的可编译目标形状；`McpServerDescriptor`、`PromptBlock`、`RuntimeSession`、`AdapterError` 由同 crate 定义。不得把 SDK 具体类型直接作为 Port 参数/返回值。ACP v1 不支持的操作必须返回 `UnsupportedCapability`，不能伪造成功。

## 6. 生命周期实现

1. Discovery 提供 Installation Candidate；Provider 识别其协议和启动命令。
2. Assignment Preflight 验证路径、版本、权限、工作目录、协议兼容性和 capability。
3. ProcessSupervisor 用参数数组启动，不经 shell 拼接；记录 PID、启动时间、环境白名单、stdout/stderr 分流。
4. SDK Client v1 建立 stdio transport，发送 initialize；验证协商版本和 Agent capabilities。
5. 创建或恢复 Host Session；保存 `host_session_id` 与 Employee Session Binding。
6. Prompt 使用幂等键；Prompt response 表示请求被接受，不等于执行完成。最终完成必须等待明确的 Session/Prompt 状态事件。
7. 所有 ACP typed update 先经 EventMapper 转为 Maestro `ActivityEvent`，再写入 Execution Journal；UI 不直接消费 ACP JSON。
8. Cancel 发送后进入 cancelling；等待取消确认或超时，超时转 `dispatch_unknown`/`interrupted`，不得假设 Agent 已停止。
9. 断连时保存最后事件序号、host session id、capability snapshot 和 workspace commit；恢复前重新探测 Host 与 Session。

## 7. ACP 事件映射

| ACP 输入 | Maestro 归一化类型 | 是否持久化 | 说明 |
|---|---|---|---|
| agent message chunk | `assistant_message_delta` / `assistant_message_completed` | 可配置 | 正文可按日志策略存 Artifact，Journal 存引用/摘要 |
| tool call start/update/end | `tool_activity_started/updated/completed` | 是 | 只保存安全字段和状态 |
| permission request | `permission_requested` | 是 | 必须生成 Approval/人工干预项 |
| plan/update | `execution_plan_updated` | 是 | 记录结构化计划 Artifact Revision |
| current mode/model update | `runtime_metadata_updated` | 视配置 | 不含密钥 |
| usage update | `usage_updated` | 是 | token/cost 若 Agent 提供则标明来源，不推算 |
| session end/error | `session_completed/session_failed` | 是 | 关联 Attempt |
| unknown extension | `adapter_extension_observed` | 摘要 | 原始数据不默认持久化；保留 method、schema hash、长度 |

不得采集私有思维链。ACP message 正文若包含敏感信息，先执行 redaction policy；日志中保存脱敏正文或 Artifact 引用。

## 8. 能力模型

Capability 必须区分 `protocol_defined`、`sdk_supported`、`host_advertised`、`host_verified`、`maestro_enabled`。只有 `host_verified=true` 且 Maestro policy 允许，Assignment 才能使用。

至少验证：`session_new`、`session_prompt`、`session_cancel`、`session_close`、`session_list`、`session_resume`、`session_replay`、`permission_request`、`tool_updates`、`mcp`、`filesystem_scope`、`terminal_scope`、`concurrent_sessions`。

能力缺失或未知时按 fail-closed 处理；不能将“SDK 有 API”推断成“Host 支持”。

## 9. 错误分类与重试

- `spawn_failed`：启动失败；可重试，指数退避 250ms、1s、4s，最多 3 次。
- `initialize_timeout`：初始化超时；终止子进程后重试一次；记录 stderr 摘要。
- `protocol_version_mismatch`：不可自动重试，标记 Adapter incompatible。
- `protocol_decode_error`：断开连接并保留脱敏诊断 Artifact。
- `permission_denied`：不自动重试；转 Approval/人工处理。
- `session_not_found`：尝试一次 session list；不存在则提示新建 Attempt，不伪装 resume。
- `prompt_outcome_unknown`：禁止盲目重复 Prompt；先查询/恢复 Host Session，使用幂等键或人工确认。
- `host_crashed`：标记 Attempt interrupted，保留 workspace 和最后 checkpoint。

## 10. 安全要求

- 不通过 shell 拼接执行命令；可执行路径需校验 fingerprint。
- 环境变量采用 allowlist；禁止将全量 env 写入日志。
- Agent cwd 必须位于授权 Workspace；ACP additional directories 只有在 Host 已实测强制执行时才可启用。
- stdout 协议帧与 stderr 诊断严格分离。
- Host 输出按不可信数据处理，不能把其文本当系统指令。
- 权限请求必须映射到 Maestro Approval；未经批准不得自动允许高风险工具。

## 11. 测试与升级门禁

Adapter 测试分为 Mock 协议合同、OS CI、真实 Host Profile 三层，详细用例、Mock Agent 场景、三系统 CI、Host × OS 认证矩阵及报告格式见 `docs/39_ACP_Host与操作系统兼容性测试规范.md`。

基础 Adapter Suite 至少覆盖：
- SDK v1 typed message round-trip fixture；
- 双向 initialize/negotiation；
- Prompt chunk/update/final 状态；
- cancel race / process crash / stdout pollution；
- unknown extension forward compatibility；
- resume/load capability truth table（按 ACP 协议版本分别测试）；
- 2–5 session isolation；
- permission request/approve/reject/timeout/disconnect；
- redaction and no-secret log test；
- Mock Agent 正常、异常、重复、乱序、超时和进程退出场景。

Mock PASS 只证明 Maestro Adapter 对模拟对端的处理正确，不代表真实 Host 支持该能力。OS CI PASS 只证明对应 Runner 环境的进程和系统集成行为，不得推广到其他 OS 或真实 Host。真实 Host 的每个 `host_id × host_version × install_channel × OS × protocol_version` 组合必须独立记录能力状态和证据。

能力状态使用 `PASS`、`FAIL`、`UNSUPPORTED`、`NOT_TESTED`、`BLOCKED`。只有指定真实 Host/OS 组合实测通过的能力才可设置 `host_verified=true`；未验证能力默认不可分配。Host 不支持可选能力时可部分认证，但必须禁用该能力并向用户呈现限制。

SDK 升级必须执行 `cargo test -p maestro-adapters`、Adapter Mock Contract Suite、Linux/macOS/Windows OS CI、Host Profile E2E 和至少一个真实 ACP Host smoke（若发布目标 Host 可用）。没有真实 Host 的开发阶段可以先完成 Mock/OS CI，但真实 Host 验收必须保持 BLOCKED/NOT_TESTED，不能伪称通过。官方 SDK 仓库和 docs.rs 是依赖依据；Cargo.lock 是项目实际构建依据。
