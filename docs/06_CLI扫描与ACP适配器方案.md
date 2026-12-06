# ARC-002 Agent Client Discovery、CLI Registry 与 ACP Adapter 技术方案

| 属性 | 值 |
|---|---|
| 文档 ID | ARC-002 |
| 文档版本 | 1.3.0 |
| 状态 | Engineering Baseline |
| 责任角色 | 产品负责人 / 技术负责人 |
| 适用产品版本 | Maestro V1.0 |
| 最后更新 | 2026-12-02 |
| 关联文档 | PRD-CLI-*、ARC-001、DOM-001、ADR-0002、TEST-001 |

## 1. 目标和边界
Agent Client Discovery 负责尽可能完整地发现本机安装的 Agent/AI 开发客户端、CLI、IDE 扩展和本地端点；CLI Registry 管理可执行入口，Client Catalog 管理被发现的客户端产品/安装实例；Adapter 对具体 CLI/Host 提供协议连接。扫描结果不代表已认证或可执行，不修改 Employee/Team/Workflow。


## 2. Discovery 范围与开放式 Provider 架构

### 2.1 设计原则
- **不以支持名单限制扫描**：扫描器的目标是发现本机已安装的常见 Agent/AI 开发客户端，而不是只列出当前已经实现 Adapter 的 CLI。
- **发现与执行接入分离**：任何发现结果都可以登记；只有经过 Adapter 能力验证的执行端点才能进入任务分配候选集。
- **Provider 可扩展**：OS Provider、Package Provider、PATH Provider、IDE Extension Provider、Known Signature Provider 和 User Path Provider 独立实现；新增客户端优先新增 Signature/Provider，不修改 Core 扫描流程。
- **不猜测、不注入**：识别依据必须是可审计证据（可执行路径、Bundle ID、包元数据、扩展 manifest、签名/版本输出）；不通过读取浏览器登录态、扫描用户私密文档或猜测应用名称来判定。

### 2.2 发现资源类型
| resource_kind | 发现对象 | 典型来源 | 可执行性 |
|---|---|---|---|
| `cli_executable` | 命令行 Agent/开发客户端 | PATH、包管理器、常见 bin 目录、手动路径 | 需匹配 CLI/ACP/API Adapter 并通过 probe |
| `desktop_app` | 桌面 Agent 客户端 | macOS .app、Windows 安装注册表/快捷方式、Linux desktop entry | 默认仅发现；有官方本地协议/CLI Adapter 后才可执行 |
| `ide_extension` | IDE 内 Agent 扩展 | VS Code/Cursor 等扩展目录及 manifest | 默认仅发现；需公开扩展接口/Adapter 才可执行 |
| `local_endpoint` | 本机服务或本地 Agent endpoint | 用户配置、已知本地服务注册信息 | 需用户授权、协议握手和健康验证 |

### 2.3 平台发现 Provider
- macOS：PATH、Homebrew/npm/pnpm 等可验证安装元数据、`/Applications` 与用户 Applications 下 `.app`、Bundle ID、Launch Services/应用注册信息、IDE 扩展目录。
- Windows：PATH、已知包管理器元数据、Uninstall 注册表、Start Menu 快捷方式、安装目录签名/版本信息、IDE 扩展目录。
- Linux：PATH、常见包管理器元数据、`.desktop` entries、常见安装目录、IDE 扩展目录。
- 所有平台：历史发现路径、用户手动添加路径、Provider Catalog 的已知签名规则。
- 不做递归全盘扫描；默认扫描范围可解释、可配置、可关闭；单 Provider/候选超时或失败不得阻塞其他 Provider。

### 2.4 初始客户端签名目录（非执行能力承诺）
| 客户端/产品族 | 需要发现的形态 | 初始识别方式 | Adapter 状态规则 |
|---|---|---|---|
| DeepSeek Harness / DSH | CLI | PATH、版本探测 | ACP Adapter 按实测能力标记 |
| Claude Code | CLI | PATH、包管理器/版本探测 | 未实现/未验证前不可分配 |
| OpenAI Codex | CLI/桌面客户端（若安装） | PATH、OS 应用发现 | 按实际公开接口验证 |
| Cursor | 桌面客户端/CLI/IDE 扩展 | OS 应用、PATH、扩展 manifest | 不因发现 Cursor GUI 就推断可控制其会话 |
| Gemini CLI | CLI | PATH、包管理器/版本探测 | 按实际协议/命令 Adapter 验证 |
| Qwen Code | CLI | PATH、包管理器/版本探测 | 按实际协议/命令 Adapter 验证 |
| OpenCode | CLI/桌面包装（若存在） | PATH、包管理器/OS 应用发现 | 按实际协议 Adapter 验证 |
| Cline / Roo Code | IDE 扩展 | VS Code/Cursor 扩展 manifest | 扩展发现不等于可控制 IDE 会话 |
| WorkBuddy | 桌面客户端/CLI（依实际发行形态） | OS 应用、PATH、用户路径 | 只接入已公开/授权接口 |
| 豆包 / Doubao | 桌面客户端、`doubao` CLI、`dbx` 开发 CLI | OS 应用发现、PATH/npm 全局 bin/版本探测 | 三类资源分别记录；`dbx` 是开发工具，不默认视为 Agent Runtime；`doubao` CLI 需单独验证调用协议 |

客户端清单是可扩展的发现目录，不是封闭白名单；未知候选可进入待识别队列。每条签名规则包含规则版本、适用 OS、证据字段、置信度、误报排除条件和 fixture。

### 2.5 豆包识别特别说明
豆包相关至少区分：
1. 豆包桌面应用：通过 OS 应用发现登记为 `desktop_app`。若没有官方可验证的本地控制接口，只展示安装状态，不启动/控制 GUI。
2. `doubao` CLI：如果用户安装了独立 Doubao CLI，作为 `cli_executable` 探测版本、帮助/能力和非交互调用行为；在确认稳定的机器可读输入输出、退出码、取消和会话语义前，Adapter 状态保持 `pending_validation`，不能直接认定兼容 ACP。
3. `dbx` / Doubao Dev CLI：作为开发工具 CLI 发现并标记 `developer_tool` capability；其项目脚手架、调试、构建能力不等于通用 Agent 执行能力，默认不可作为 Workflow Agent Executor。

豆包官方开发者资料说明 Doubao Dev CLI 用于应用插件项目初始化、登录、调试、构建和发布；Doubao CLI 的独立终端产品能力需与开发工具 CLI 分开识别。所有版本和命令探测以实际安装包/官方文档为准。


## 3. Registry 模型
每个安装实例保存 installation_id、cli_kind、display_name、canonical_path、version_raw/normalized、binary_fingerprint、install_source、adapter_id/version、transport、protocol_versions、health_state、auth_state、capability_snapshot、last_scan_id、last_checked_at、last_error、enabled。Fingerprint 用规范路径、文件属性、版本和可验证签名/哈希组成，不含凭证。

状态分别维护：Discovery (`discovered/missing/duplicate/unsupported`)、Health (`unknown/healthy/degraded/unhealthy`)、Auth (`unknown/required/valid/expired/failed/not_applicable`)、Adapter (`unsupported/available/error`)。不得合并为一个模糊 `available`。

## 4. 启动扫描
1. Daemon 初始化 DB 和本机实例锁后启动后台增量扫描；Desktop 先显示壳和扫描进度。
2. 并行运行各 Discovery Provider：PATH/包管理器、OS 应用注册信息、常用安装目录、IDE 扩展目录、历史路径和用户手动路径；不得进行递归全盘扫描。
3. 对候选路径 canonicalize、校验可执行权限、识别 CLI 类型、执行版本探测（参数数组，无 shell）。
4. 候选按文件实体、Bundle ID/包标识和 fingerprint 去重；保留所有 discovery source 与证据。
5. 每个发现项先登记资源类型和识别置信度；Adapter 能力另行探测。未识别客户端也保留为 `unclassified_candidate`，不丢弃。
6. Health/Auth probe 使用独立超时和安全环境变量白名单；认证凭证不复制到 DB。
7. 写入 scan run/candidates/Registry，按 installation changed 生成事件。
8. 扫描失败只影响单候选，不阻塞主窗体或其他 CLI。

Full Scan 由用户主动触发；路径失效标记 Missing，不删除历史 Binding。路径变更或版本变化产生新 fingerprint/installation generation，旧 Host Binding 保留历史。

## 5. Adapter Trait / 生命周期
```rust
#[async_trait]
pub trait AgentAdapter: Send + Sync {
  async fn probe(&self, installation: &CliInstallation) -> ProbeResult;
  async fn connect(&self, installation: &CliInstallation, config: ConnectConfig) -> Result<HostConnection>;
  async fn initialize(&self, connection: &mut HostConnection, supported: ProtocolRange) -> Result<NegotiatedCapabilities>;
  async fn create_session(&self, connection: &mut HostConnection, request: NewSessionRequest) -> Result<HostSessionInfo>;
  async fn resume_session(&self, connection: &mut HostConnection, request: ResumeSessionRequest) -> Result<ResumeResult>;
  async fn send_prompt(&self, connection: &mut HostConnection, request: PromptRequest) -> Result<PromptAcceptance>;
  async fn cancel(&self, connection: &mut HostConnection, session: HostSessionRef) -> Result<CancelResult>;
  async fn close_session(&self, connection: &mut HostConnection, session: HostSessionRef) -> Result<()>;
  async fn next_event(&self, connection: &mut HostConnection) -> Result<Option<NormalizedHostEvent>>;
}
```
Trait 为概念签名；实际实现必须支持超时、取消、重连、进程退出、错误分类和事件背压。Core 不允许按 CLI 产品名分支。

## 6. ACP 协议适配规则
- 每次连接执行 `initialize`，按双方支持的版本协商；协议版本、Agent capabilities、Client capabilities 写入 Binding Snapshot。
- v1 与 v2 的 Prompt 生命周期不可混用。v1 prompt 请求通常保持 pending 到 turn 结束，最终响应携带 stopReason；v2 prompt 响应确认消息已插入，运行/结束状态通过 `session/update` 的 `state_update` 表示。Adapter 必须按协商版本解析，统一输出内部 `prompt_accepted / running / requires_action / idle / completed / cancelled / failed` 事件。
- v2 要识别 prompt idempotencyKey 和 messageId；丢失响应时无 idempotency support 不允许安全重发。
- ACP 标准 Session 基础能力按声明判断：new/list/resume/close/prompt/cancel/update；可选能力必须从 Agent capability 读取，不能假设 file events、additionalDirectories、permission 或 load 都存在。
- 未知扩展字段/事件应记录协议版本和类型，安全过滤后保留诊断，不得把原始私有 payload 全量写入事件。
- ACP v1 和 v2 的 transport、method 和 event 差异只存在 Adapter 层。v1/v2 Schema 和 migration 参考 `docs/references/技术资料与外部协议来源.md`。

## 7. DSH 首个 Adapter Profile
V1.0 首选官方 DeepSeek Harness `dsh --profile acp` 的 stdio ACP v1 Profile。官方仓库当前文档声明 ACP v1，并提供 `session/list`、`session/resume`、`session/close`；`session/resume` 恢复持久会话但不回放历史 transcript，当前 Profile 不应声明 `session/load`。Maestro 必须使用自己的 Event/Attempt 历史重建工作台时间线。该声明是选型参考，不替代目标操作系统和用户安装版本的 I0.1 实机验证。

DSH `headless` Profile 与 ACP Profile 是不同入口：`headless --session-id` 不能证明 ACP Adapter 存在相同的 `session/load` 或 transcript replay 能力；V1.0 只接入 `--profile acp`，除非单独 ADR 批准并测试 Headless Adapter。适配器 Profile 必须由实际安装环境确定 command、arguments、stdio/endpoint、ACP version、initialize capabilities、session methods、prompt semantics、cancel semantics、permission mechanism、cwd behavior、resume behavior 和版本指纹。

若实际 DSH Host Profile 使用 ACP v1：按 v1 prompt response `stopReason` 归一；官方当前 ACP Profile 可按 `session/list`、`session/resume`、`session/close` 能力探测，但不能假设 transcript replay。`session/load` 仅在 Host 明确 advertise/实现并通过 fixture/实机测试时启用。ACP v2 截至 2026-12-02 仍以 Draft/unstable-v2 文档和协议实现演进为准，不作为首发默认；如连接协商到 v2，则使用独立 parser，按 prompt 接收响应 `messageId` 和 `session/update state_update` 判断完成，不能按 v1 prompt pending 语义处理。

## 8. Capability Snapshot
能力 key：`session.create/list/resume/load/cancel/close`（每项独立探测；尤其区分 resume 与 transcript replay/load）、`prompt.idempotency`、`prompt.concurrent_acceptance`、`stream.state_updates`、`tool_events`、`permission_requests`、`file_events`、`additional_directories`、`structured_output`、`worktree_safe`（Maestro 自测，不是 ACP 标准能力）。值支持 `true/false/unknown/partial` 并保存证据来源和检测时间。

## 9. 进程与日志
- stdio 时 stdout 只承载 JSON-RPC；stderr 用于诊断日志，不能将 stderr 文本当协议事件。
- 子进程启动用可执行路径 + 参数数组，不经过 shell；环境变量按白名单继承。
- 保存 PID、启动时间、exit code、signal、restart count 和 transport error。
- 超时后先请求 cancel，再根据 Host 实际响应和进程状态确定中断；不得仅因 IPC 断连标记成功。
- Adapter 每个连接有独立读写循环和 session routing，不允许一个 session 事件串到另一个 session。

## 10. V1.0 交付范围与测试
首个可用执行 Adapter 一个（首选 DSH），但发现范围从第一天覆盖多种 CLI、桌面客户端和 IDE 扩展。扫描到但无 Adapter 的资源展示为“已发现 / 暂不可执行”，不得混入可分配列表。合同测试覆盖版本协商、session new、prompt、events、cancel、disconnect、resume capabilities、权限请求和未知事件；真实 Host 测试记录安装 fingerprint 和版本。

## 官方 ACP SDK 依赖规范
Maestro ACP Client 必须使用官方 Rust SDK `agent-client-protocol`，稳定协议 v1；精确 crate 版本由 Cargo.lock 固定。禁止自行实现 JSON-RPC framing。SDK 仅位于 Adapter 层；Host 是否支持具体能力仍需实测。完整接口、Feature 和错误策略见 `docs/36_ACP通用客户端SDK集成与Adapter实现规范.md`。
