# ACP Host × OS 兼容性测试与认证规范

**文档 ID：** DOC-039  
**版本：** 1.0.0  
**适用基线：** Maestro V1.8.x / ACP v1 stable  
**状态：** Implementation Baseline

## 1. 目标与原则

本规范定义 Maestro 如何在不预先拥有多台实体设备、多个操作系统和多种真实 Agent Host 的情况下，建立可重复的 ACP 兼容性验证体系。测试分为三个互不替代的层次：

1. **协议/Adapter 模拟测试**：使用 Mock ACP Agent 验证 Maestro ACP Client/Adapter 的协议处理、状态机、错误处理和事件映射。
2. **操作系统集成测试**：在 CI 提供的 Linux、macOS、Windows Runner 上验证进程、stdio、路径、信号/退出、超时和文件权限等 OS 行为。
3. **真实 Host 集成测试**：对具体 Agent Host 的具体版本、OS 和安装方式执行真实测试，验证 Host 的实际能力和边界。

Mock 测试通过不代表真实 Host 兼容；CI Runner 通过不代表所有真实用户设备兼容；一个 Host/OS 组合通过不代表其他 Host/OS 组合通过。

**不以“拥有设备/客户端”作为开发前置条件。** 开发早期先完成 Mock 和 CI 自动化；真实 Host 按可获得性逐步认证。没有真实证据的能力必须保持 `NOT_TESTED`，不得推断为 `PASS`。

## 2. 测试对象与职责

| 测试组件 | 被测对象 | 主要职责 | 不能证明什么 |
|---|---|---|---|
| Maestro ACP Adapter Test Harness | Maestro ACP Adapter | SDK 调用、协议协商、事件映射、Permission Bridge、Session 状态机、错误分类 | 真实 Host 是否实现该能力 |
| Mock ACP Agent | Maestro ACP Adapter 的对端 | 可控地产生协议行为、故障、时序和边界条件 | 真实 Agent 的产品行为 |
| OS CI Matrix | Maestro Adapter + Mock Agent | 多 OS 进程/stdio/路径/权限/退出行为 | 真实用户桌面环境所有特性 |
| ACP TCK（若适用） | ACP Agent Host | 复用上游一致性用例检查 Host 协议行为 | Maestro Client 的正确性；未覆盖的 Host 扩展 |
| Real Host Profile E2E | 指定 Host × OS × 版本 | 验证真实 Session、权限、恢复、取消和工具行为 | 未测试的其他版本/OS/安装渠道 |

ACP TCK 是可选的上游 Host 一致性辅助工具；接入前必须核对其当前维护状态、协议版本、测试角色和适用范围。不能把 TCK 结果代替 Maestro Adapter 自身测试或真实业务场景 E2E。

## 3. 能力状态模型

每个 Host 能力都应保存以下证据维度：

- `protocol_defined`：该协议版本是否定义此能力。
- `sdk_supported`：当前锁定 SDK 是否提供对应类型/API。
- `host_advertised`：Host initialize/capability 响应是否声明支持。
- `host_verified`：指定 Host × OS × Host Version 的真实测试是否通过。
- `maestro_enabled`：Maestro 产品策略是否允许将能力提供给工作流。

能力结果使用以下状态，不允许将布尔值混成单一 `supported`：

| 状态 | 定义 | Maestro 行为 |
|---|---|---|
| `PASS` | 指定组合真实测试通过，证据完整 | 可按策略启用 |
| `FAIL` | Host 声明支持或合同要求支持，但实测不符合预期 | 禁用该能力；阻断该 Host Profile 认证或升级 |
| `UNSUPPORTED` | Host 明确未实现/未声明，或协议版本不定义该能力 | 不启用能力；允许其他能力继续认证 |
| `NOT_TESTED` | 无实测证据、证据过期或组合不匹配 | 默认禁用；不得展示为已验证 |
| `BLOCKED` | 测试因环境、凭证、许可证、设备或外部依赖无法执行 | 记录阻塞原因，不得等同 PASS/UNSUPPORTED |

能力可独立认证。例如 Host 不支持 Resume，但 Session 创建、Prompt、Permission 均通过，则 Host 可在禁用 Resume 的限制下被部分认证；不能因此宣称完整兼容。

## 4. Mock ACP Agent 设计

Mock Agent 应作为独立测试进程，通过与真实 Agent 相同的 ACP stdio transport 和官方协议 SDK 类型进行通信。优先使用官方 ACP Rust SDK 构造 Mock Agent；测试不得自行实现另一套与生产不一致的 JSON-RPC 协议栈。Mock 只在测试代码中使用，不进入生产 Agent 发现列表。

### 4.1 场景配置

Mock Agent 至少支持以下可配置场景：

| 场景 ID | 行为 | 断言重点 |
|---|---|---|
| `normal_lifecycle` | initialize → new session → prompt → message/tool update → completed | 生命周期、事件顺序、终态正确 |
| `permission_approve` | 发起权限请求，收到批准后执行模拟副作用 | 批准与实际执行关联，request ID 不串线 |
| `permission_reject` | 发起权限请求，收到拒绝后不执行模拟副作用 | 拒绝后副作用计数为 0 |
| `permission_disconnect` | 权限请求发出后断开连接 | 不得默认批准；状态进入未知/中断处理 |
| `session_reuse` | 已创建 Session 再次连接/加载 | 使用同一 Host Session ID，未意外新建 |
| `resume_supported` | 中断后按协议版本支持的机制恢复 | 恢复目标、历史/状态与 checkpoint 一致 |
| `resume_unsupported` | 不声明恢复能力或返回明确 unsupported | Maestro 返回 UnsupportedCapability，不伪造成功 |
| `prompt_response_lost` | Prompt 已被 Host 接收，但响应丢失 | 不盲目重复执行；进入 outcome unknown/reconcile |
| `cancel_race` | Cancel 与完成事件竞争 | 不重复终态、不提前释放 Lease |
| `host_crash` | Prompt 中进程退出/被杀 | Attempt interrupted/unknown，保留诊断证据 |
| `slow_or_hang` | initialize/prompt/cancel 指定阶段超时 | 超时分类、进程清理和状态机正确 |
| `duplicate_update` | 重复发送同一更新 | Journal 幂等，不重复推进状态 |
| `unknown_extension` | 发送未知扩展/未知字段 | 不崩溃；安全摘要记录；不误解析为已知事件 |
| `stdout_pollution` | 在协议 stdout 输出普通日志 | 协议错误、连接关闭、诊断脱敏 |
| `stderr_diagnostics` | stderr 输出日志 | 不污染 ACP 帧，不泄露 secret |
| `concurrent_sessions` | 同一 Host 运行多个隔离 Session | Session/事件/权限请求互不串线 |

### 4.2 Mock 行为可控性

Mock 支持通过 fixture 配置：响应延迟、事件顺序、断连阶段、退出码、重复次数、能力声明、权限请求参数、Session ID 和恢复结果。随机故障必须使用固定 seed 并记录 seed；常规回归优先使用确定性 fixture，避免不稳定测试。

模拟“权限批准”时只执行测试目录内的可观测副作用，例如创建唯一标记文件；拒绝场景断言该文件不存在。禁止在测试中执行真实危险命令或访问用户目录。

## 5. Session、Permission、Resume 验收标准

### 5.1 Session

- `session_new`：新建后返回非空 Host Session ID，并建立 Maestro Employee Session Binding。
- `session_reuse`：仅在 Host 明确支持并实测通过时复用原 Host Session ID；不得跨 Employee、Project 或 Host fingerprint 复用。
- `session_isolation`：并发至少 2 个 Session，Prompt、事件、权限请求和终态不可交叉。
- `session_close`：关闭后状态明确；不能将 Host 未确认关闭误报为已关闭。
- Session ID 是 Employee Session 的运行时身份，不等于 Role ID、Team Member ID 或 Workflow Run ID。

### 5.2 Permission

- 收到 permission request 后必须创建可追踪的 Maestro Approval，并保存 request ID、工具名、脱敏参数摘要、Attempt/Session 关联。
- `allow` 只有在用户/策略明确批准且 Host 接受该响应后才能进入允许状态。
- `reject`、超时、Daemon 崩溃、响应丢失和连接断开均不得降级为 allow。
- 拒绝测试必须验证 Agent 没有执行对应模拟副作用，而不仅是验证 UI 显示“已拒绝”。
- 权限请求参数按 allowlist 脱敏；禁止记录密钥、完整环境变量或私有思维链。

### 5.3 Resume

Resume 必须按 ACP 协议版本分别定义用例，不得将不同版本的操作名称或语义混为一个通用测试。ACP v1 使用其定义的 Session Load 行为；若未来启用 ACP v2，需单独验证 v2 Resume 行为、SDK feature、Schema 和 Host 实现。

- 先区分“重新连接/加载 Session”与“恢复中断的执行”。二者不是同一能力。
- 真实恢复测试必须在执行中断后进行，并验证恢复的 Host Session、对话/任务上下文、工具状态和工作区 checkpoint。
- 仅恢复历史对话但无法确认未完成工具操作状态时，不得宣称完整执行恢复；应进入 `dispatch_unknown` 或人工 reconcile。
- 不支持恢复时必须返回 `UNSUPPORTED`，并提供新 Attempt/人工恢复路径。
- 不得因恢复请求超时而自动重发原 Prompt。

## 6. OS CI 测试矩阵

初始 CI 至少覆盖下列 Runner。具体 Runner 镜像版本、架构和工具链应记录在 CI Artifact 中：

| OS | 建议 Runner | 必测项 |
|---|---|---|
| Linux | Ubuntu LTS runner | executable bit、PATH、stdio、signal/exit、权限/文件模式、路径大小写、进程清理 |
| macOS | macOS runner | executable 权限、PATH/应用启动差异、stdio、进程退出、路径与文件系统行为 |
| Windows | Windows runner | `.exe` 启动、CreateProcess 参数、stdio 编码/换行、进程树终止、路径分隔符、文件锁 |

### 6.1 CI 自动化原则

1. 每次 Adapter 相关 PR 执行编译、单元测试、Mock Contract Suite。
2. OS matrix 在 Linux/macOS/Windows 分别启动 Mock Agent，运行共同用例集。
3. 平台特有测试使用明确的 `skip_reason`；不得静默跳过。
4. 归档测试报告、Host/Mock 版本、OS image、Rust toolchain、Cargo.lock hash 和 fixture version。
5. 定时任务可执行更长时间的 chaos/retry 测试；PR 阶段保持稳定、可重复。
6. CI Runner 的 `PASS` 只代表该 Runner 环境，不自动赋值给真实 Host Profile。

### 6.2 CI 工作流参考

以下为实施参考，不表示文档包已经包含或执行了真实 GitHub Actions 工作流。仓库落地时按实际 workspace/package 名称调整：

```yaml
name: ACP Adapter Compatibility
on:
  pull_request:
    paths:
      - 'src-tauri/crates/maestro-adapters/**'
      - 'src-tauri/Cargo.toml'
      - 'src-tauri/Cargo.lock'
      - 'tests/acp/**'
  workflow_dispatch:

jobs:
  adapter-mock:
    strategy:
      fail-fast: false
      matrix:
        os: [ubuntu-latest, macos-latest, windows-latest]
    runs-on: ${{ matrix.os }}
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
      - run: cargo test -p maestro-adapters acp::
      - run: cargo test -p maestro-adapters --test acp_mock_contract
      - run: cargo clippy -p maestro-adapters -- -D warnings
```

CI Action 版本和供应链策略由仓库统一治理；生产环境不得不经审查直接复制示例。

## 7. 真实 Host × OS 认证矩阵

兼容性主键至少为：

`host_id + host_version + install_channel + os + os_version + architecture + protocol_version + adapter_version + sdk_version`

每个组合独立维护记录。Host 升级、ACP SDK 升级、OS 大版本升级、安装渠道变化或 Adapter 关键变更后，原认证按策略过期并重新执行受影响用例。

### 7.1 最小真实 Host Smoke

每个新 Host 至少完成：

1. 发现/启动：使用扫描得到的真实可执行路径和 fingerprint 启动，不经过 shell 拼接。
2. Initialize：记录协商协议版本和 capability snapshot。
3. Session：新建 Session、Prompt、结束、关闭；记录 Host Session ID（脱敏/不可逆标识可替代原值）。
4. Streaming：验证消息和工具状态更新顺序。
5. Permission：至少执行一次真实拒绝测试；若 Host 不提供权限请求，则记录 `UNSUPPORTED` 和证据。
6. Cancel：执行中取消，确认 Host 是否停止；超时不能推断停止。
7. Resume/Load：中断后按协议版本测试；若只支持加载历史，明确标注不支持执行恢复。
8. Isolation：至少两个 Session 不串线；如 Host 不支持并发，记录限制。
9. Privacy：确认日志无 token、密钥、完整环境变量和私有思维链。
10. Failure：执行一次断连/进程退出恢复测试，确认 Attempt 状态和重试策略。

真实 Host 测试必须在专用测试项目、专用工作目录和最小权限下执行；不得对用户真实项目做破坏性测试。

### 7.2 证据记录格式

每次运行生成一份机器可读 JSON 报告和人类可读 Markdown 摘要，至少包含：

```json
{
  "host_id": "example-host",
  "host_version": "1.2.3",
  "install_channel": "local-cli",
  "os": "macos",
  "os_version": "14.x",
  "architecture": "aarch64",
  "protocol_version": "acp-v1",
  "sdk_version": "locked-from-cargo-lock",
  "adapter_version": "git-commit-sha",
  "fixture_version": "acp-host-suite-1",
  "tested_at": "RFC3339 timestamp",
  "capabilities": {
    "session_new": {"status": "PASS", "evidence": ["TC-ACP-001"]},
    "permission_request": {"status": "UNSUPPORTED", "reason": "Host did not advertise permission requests"},
    "session_resume": {"status": "NOT_TESTED", "reason": "No resumable interruption scenario executed"}
  },
  "artifacts": ["test-report.json", "sanitized-stderr.txt", "environment-manifest.json"]
}
```

示例字段值仅用于格式说明。报告禁止包含原始 secret、完整 prompt 或私有思维链。证据应包含测试用例 ID、结果、日志/Artifact hash、失败摘要、执行人或 CI run URL。

## 8. Host 认证门禁与发布策略

- **Adapter 可合并门禁**：本地单测、Mock Contract Suite、Linux/macOS/Windows CI 全部通过；有明确 skip 的平台特例需 Reviewer 批准。
- **Host 可分配门禁**：该 Host 至少在目标 OS 完成真实 Host Smoke；必须 `initialize`、`session_new`、`prompt`、`cancel` 的实际行为符合安全要求。Permission/Resume 等可选能力逐项显示状态，未验证能力禁用。
- **Host 完整认证门禁**：计划对外宣称支持的能力均已在对应组合真实测试通过；没有 `FAIL` 或未处置的 `BLOCKED`。
- **升级门禁**：SDK、Host、OS 或 Adapter 升级后，按变更影响重新跑对应矩阵；不能沿用不匹配版本的 PASS。
- **禁止规则**：不得把 Mock PASS 复制为 Host PASS；不得把某 OS PASS 推广到其他 OS；不得将 NOT_TESTED 当 UNSUPPORTED 或 PASS；不得以 SDK API 存在推断 Host 实现。

## 9. 建议实施顺序（单机起步）

| 阶段 | 所需资源 | 工作内容 | 完成标志 |
|---|---|---|---|
| A. 本地协议测试 | 一台开发机 | 实现 Mock Agent 与 Adapter Harness，覆盖正常、权限、Resume、取消、异常和并发 fixture | 本机 Mock Contract Suite 全通过 |
| B. 三系统 CI | 一台开发机 + CI 账号 | 配置 Linux/macOS/Windows Runner，执行同一套 Mock 用例 | 三系统 CI 结果和 Artifact 可追溯 |
| C. 首个真实 Host | 一种真实 ACP Host + 一台目标 OS | 执行最小真实 Host Smoke，填充 Host Profile | 至少一个真实 Host/OS 组合完成认证 |
| D. 扩展矩阵 | 按需增加 Host/OS | 新增组合时重用公共 Suite，只补充 Host-specific 行为 | 每个组合独立报告，不复制其他组合状态 |

如果暂时没有任何真实 ACP Host，A/B 阶段仍可先完成；I2.0 的“真实 Host 验收”保持 Blocked/Not Tested，不得阻塞 Adapter 模拟测试开发，也不得宣称真实 Host 已兼容。

## 10. 与现有任务和测试的映射

- `TASK-I2.0-001`：负责 SDK/Adapter Test Harness、Mock Agent、OS CI Contract。
- `TASK-I2.0-002`：负责 Session、Permission、Resume 能力映射与状态机用例。
- `TASK-I2.0-009`：负责真实 Host Smoke、隐私负向用例、兼容性报告归档和发布验收。
- `docs/15_测试策略与验收计划.md`：维护 TC-091 及后续 ACP 测试用例。
- `docs/36_ACP通用客户端SDK集成与Adapter实现规范.md`：定义协议和 Adapter 实现边界；本文件定义测试矩阵和认证证据。

I2.0 退出条件中的“至少一个真实 Host 实测”是 Host 发布/可分配门禁，不要求在 Mock/OS CI 阶段之前先采购多种设备或接入多个 Host。若当前环境没有真实 Host，必须将该项标记为外部阻塞，不能以模拟结果替代。
