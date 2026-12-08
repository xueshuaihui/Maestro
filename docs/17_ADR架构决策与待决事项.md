# ADR-INDEX 架构决策记录与验证门禁

| 属性 | 值 |
|---|---|
| 文档 ID | ADR-INDEX |
| 版本 | 1.3.0 |
| 状态 | Engineering Baseline（验证门禁除外） |
| 责任角色 | 技术负责人 / 产品负责人 |
| 关联 | ARC-001..006、DOM-001、DB-001、API-001、TEST-001 |

## 1. 已接受的决策
| ADR | 主题 | 决策 | 状态 |
|---|---|---|---|
| ADR-0001 | 产品对象模型 | Work Item 是业务入口；Team/Workflow 是独立资产；Employee 不绑定 Team/CLI/Session；CLI 在 Task Assignment 选择 | Accepted |
| ADR-0002 | Agent 接入 | ACP 为首选会话协议；v1/v2 分 Driver 适配；非 ACP Host 只能经独立 Adapter 接入 | Accepted |
| ADR-0003 | 桌面架构 | Tauri Desktop + 独立 Maestro Daemon；不控制 ChatGPT 网页、不依赖 DOM | Accepted |
| ADR-0004 | 本地数据 | SQLite 是 V1.0 权威持久化；schema snapshot + 不可变 migration；事件/Outbox 与领域写事务同库 | Accepted |
| ADR-0005 | 会话身份 | Employee Session 与 Host Session Binding 分离；按 Employee+Project+Work Item Context 隔离；同 Work Item 内复用 | Accepted |
| ADR-0006 | 状态事实来源 | Daemon 数据库是权威状态；UI 为投影；Agent 不能直接写 Runtime 状态 | Accepted |
| ADR-0007 | V1.0 Host | 首个实机 Host Profile 以 DSH ACP v1 为验证起点；若实际安装环境不满足 Gate，I0.1 提交替代 Host/协议 ADR，不伪造通过 | Accepted with Gate |
| ADR-0008 | 本地 IPC | 契约传输中立；按平台使用 UDS/Named Pipe，若 OS 集成验证失败才使用 loopback WS + 短期认证 | Accepted with Gate |
| ADR-0009 | Artifact | SQLite 元数据 + 用户数据目录的内容寻址文件存储；SHA-256 验证；不把外部任意路径当 Artifact URI | Accepted |
| ADR-0010 | 派发可靠性 | Transactional Outbox + local idempotency + dispatch_unknown；不承诺外部 exactly-once | Accepted |
| ADR-0011 | 研发任务和返工 | Development Task 独立于 Workflow Node；执行映射为 Node Task generation；Defect 用有界 Rework Cycle，不在 DAG 中形成环 | Accepted |
| ADR-0012 | 并行代码隔离 | 同一 Repo 并行写任务各自 Worktree/Branch；失败时阻断并行或显式串行共享锁 | Accepted |
| ADR-0013 | 员工执行并发 | Employee 全局一个前台写执行 Lease；Claim 不等于 Lease；Lease 只有 Host 确认停止后释放 | Accepted |
| ADR-0014 | Work Item 修订 | 每次需求内容/验收/Project/资产版本变化创建新 Revision；已有 Run 固定旧 Revision；新 Revision 由用户显式启动新 Run | Accepted |
| ADR-0015 | 事件存储 | V1.0 使用同一 SQLite `events` 表作为持久化事件事实源；游标回放和投影；性能不足再引入专用 Event Store | Accepted |
| ADR-0016 | 应用退出 | 关窗口默认隐藏到托盘；用户显式 Quit 时选择继续后台运行或受控停止；不可确认 Host 停止时保留 Daemon 监督和 Unknown 状态 | Accepted |
| ADR-0017 | 主机权限 | 用户授权根目录 + Daemon 路径校验为基础；Host/OS sandbox 能力按 profile 标注 enforced/best-effort/unsupported，不宣称统一强沙箱 | Accepted |
| ADR-0019 | 组件库与视觉基线 | antd v6 为唯一基础库；`@maestro/ui` 是单包内路径别名而非独立子包；视觉回归取"CI DOM 结构基线 + 真实客户端像素截图"双层 | Accepted |
| ADR-0020 | Desktop↔Daemon 临时通道 | I1.1 期间桌面与自 spawn 的最小真实 Daemon 走 `127.0.0.1` 临时端口 + JSON-RPC 2.0 契约信封（传输外壳承载一次性 token）；存活取"心跳新鲜 + 800ms 真探活"双判据；父亡用 stdin EOF；004 落地时由 `maestro-ipc` 收编，不得并列第二套协议 | Accepted |

## 2. 受控验证门禁（不是未定义需求）
以下项目属于环境/Host/平台实测事实，不能仅凭静态文档决定。每项都有责任人、证据和退出动作。
| Gate | 验证内容 | 迭代/责任 | 必须记录的证据 | 失败时动作 |
|---|---|---|---|---|
| G-OS-01 | 首发构建 OS/最低版本、托盘、自动更新和签名路径 | I0.1 / Desktop Lead | OS 版本、安装包、权限/托盘 Smoke | 通过 ADR-0003 修订目标平台；禁止宣称未测平台支持 |
| G-HOST-01 | 本机 DSH command、fingerprint、ACP 版本、initialize 能力 | I0.1 / Adapter Lead | 可执行文件路径(脱敏)、版本、Initialize JSON fixture、日志 | 选择另一受支持 Host 或限制 V1.0 Host；不得伪通过 |
| G-HOST-02 | session new/list/resume/load/cancel/close、permission 和 cwd | I0.1 / Adapter + QA | 每项 capability true/false/unknown + 真实调用记录 | 不支持项标成 false/unknown，关闭对应 UX/路径 |
| G-IPC-01 | UDS/Named Pipe 认证与重连 | I0.1 / Desktop + Daemon | 本地非授权进程拒绝、掉线重连和事件补拉 | 采用 loopback 受控 fallback，保留安全用例 |
| G-LIFECYCLE-01 | Window close、tray、Quit、Daemon detach/stop | I0.1 / Desktop | 活动任务下每条退出路径的 Host/Lease 状态 | 不支持后台运行时调整产品文案和策略 |
| G-PERMS-01 | Host 是否实际强制 cwd、目录授权和命令权限 | I0.1 / Security | OS/Host enforcement matrix、越权测试 | 不支持的能力限制任务类型并逐次确认 |

## 3. 关键业务选择已冻结
- Session scope：`work-item:<work_item_id>`；项目级维护任务 `project-ops:<project_id>`。不同 Work Item 不复用 Host 对话历史。
- Work Item：内容变更是新 Revision；已运行 Run 不被修改；显式新建 Run 才采用新 Revision。
- Event Store：V1.0 SQLite events；表内 cursor 全局单调，不使用进程内时间戳代替游标。
- 迭代/开发任务：架构师的 Iteration/Development Task 是产品运行数据；Maestro 自身的 `TASK-*` 是研发 Backlog，两种对象命名空间独立。
- 缺陷返工：Rework Cycle 每轮产生新的 Dev Task Node Task generation；重试/恢复只新建 Attempt，不增加 generation。

## 4. ADR 变更流程
每条新 ADR 包含背景、约束、候选方案、决策、后果、状态、验证证据、日期和参与角色。Accepted 决策被推翻时创建 Superseding ADR，并同步 DB/API/UX/Task/TC；禁止静默改写历史。


## ADR-0019：Ant Design v6 组件库、`@maestro/ui` 形态与视觉回归基线

- **编号**：ADR-0019（ADR-0018 已由维护者在独立 stash 中占用，编号不复用）
- **日期**：2026-12-07
- **参与角色**：Desktop Implementer、Code Reviewer、Project Maintainer（批准 PCR-I1.1-014-001..004）
- **状态**：Accepted（由 `TASK-I1.1-014` 落地，证据见 `docs/iterations/i1.1/TASK-I1.1-014/`）

### 背景
`docs/24`（FE-001）与 `docs/28`（FE-002）要求 V1.0 使用 Ant Design v6 作为唯一基础 UI 库、业务代码只能经 `@maestro/ui` 导入，并要求"关键页面视觉回归"。但仓库是单包 pnpm workspace（`src/pnpm-workspace.yaml` 的 `packages: ['.']`），`@maestro/ui` 的物理形态、组件测试如何进入 CI、视觉回归以何种形式沉淀，三处都无定义。

### 约束
- 不新增 workspace 拓扑：`scripts/check_licenses.py` 以 `src/node_modules` 为扫描根，CI 以 `src` 为 `working-directory`，Tauri 前端入口固定为 `src`；引入子包会同时触碰这四处。
- CI 必须能在无浏览器、无图形环境的 runner 上执行组件测试（AC-04）。
- 真实客户端验证已是强制 Gate（D-10 / `docs/44`），像素级证据已有归属。

### 候选方案
1. 新建 `src/packages/ui` 真实子包 + Storybook 服务器 + Playwright 像素回归。
2. 单包内路径别名 + 自建组件展示页 + DOM 结构快照。
3. 不做任何视觉基线，仅保留组件单测。

### 决策
采用方案 2：
- `@maestro/ui` 是模块别名（tsconfig `paths` × 2 + Vite `resolve.alias`，三处必须同源），映射到 `src/src/shared/ui/`；业务代码禁止直接 `import … from "antd"`，由 `surface.test.ts` 的源码扫描守护。
- 组件展示页是**诊断区子路由** `/diagnostics/design-system`，不是第 15 项一级导航（`TASK-I1.1-002` 已按 14 项 Gate 通过）。
- 视觉基线分两层：CI 层为 `react-dom/server` 渲染的结构快照（class、状态标记、aria、scope、label），真实客户端层为 Gate 截图。

### 后果
- **正面**：零 workspace 拓扑变更；组件测试在纯 Node 下可跑（实测 antd v6 在 `renderToStaticMarkup` 下产出可断言的 3.5 KB 真实 DOM）；导入纪律可自动化验证，不依赖口头约定。
- **负面/限制**：DOM 基线不捕获纯视觉漂移（颜色、间距、字体渲染）——该缺口由真实客户端 Gate 的人工判读截图覆盖，**不是**逐像素机器比对；若未来引入 Playwright，须另立 D2 决策并复核 license 白名单。
- **技术陷阱（已在代码中固化为注释与测试）**：
  - pnpm 严格隔离使 `@ant-design/icons` 即使作为 antd 的传递依赖存在也不可直接 import（`ERR_MODULE_NOT_FOUND`），必须显式声明直接依赖。
  - `antd/locale/zh_CN.js` 是 `module.exports = require(...)` 形态；Vite 与 Node ESM 对 default 导入的语义不同，必须运行时探测，否则一边类型通过、另一边运行时拿到 `{ default }` 包装。
  - `tsc` 的 `paths` 只改类型解析，编译产物仍保留裸标识符；Node 侧由 `src/scripts/alias-hooks.mjs` 提供同名解析，测试才跑得起来。

### 验证证据
- `src/src/shared/theme/tokens.test.ts`（5 项）、`src/src/shared/ui/antd/surface.test.ts`（5 项）、`src/src/features/design-system/components.test.tsx`（19 项）、`design-system.test.tsx`（5 项），共 31 项组件测试。
- CI `front-end workspace` job 的 `unit test` 步骤（`pnpm test`）内执行的组件测试；`test:components` 由 `pnpm test` 串联，失败按测试名归因（PCR-005：不新增工作流步骤）。
- 真实客户端 Gate：`CLIENT-TASK-I1.1-014-01..04`。

## ADR-0020：Desktop↔Daemon 的最小真实通道、依赖边界与向 `maestro-ipc` 的收敛路径

- **编号**：ADR-0020
- **日期**：2026-12-08
- **参与角色**：Desktop Implementer、Code Reviewer、Project Maintainer（批准 PCR-I1.1-015-002/003）
- **状态**：Accepted（由 `TASK-I1.1-015` 落地，证据见 `docs/iterations/i1.1/TASK-I1.1-015/`）

### 背景
`TASK-I1.1-002` 交付的 Dev/Diagnostics Screen 只显示硬编码 `DISCONNECTED`：桌面壳没有 Daemon 进程，也没有任何 IPC 通道。`TASK-I1.1-003`（Daemon 单实例生命周期与监督）的验收必须从真实客户端观测，而 003 及其后继任务都没有客户端写权限，于是形成 `DB-I1.1-003-001`（D2）识别的集成缺口：必须先在桌面壳内接上**真实可观测**的 Daemon，才能让 003 的 Gate 可执行。

### 约束
- 根 workspace `src-tauri/Cargo.lock` 冻结为零第三方 crate（D-K7 / `ci-plan` digest）；`src-tauri/desktop` 自 001 起是独立 workspace，已含 `tauri`/`serde`。
- `contracts/ipc.schema.json#/$defs/CommandEnvelope|SuccessResponse|ErrorResponse` 均为 `additionalProperties: false`，鉴权信息无法塞进信封。
- 卡片冻结「不新增 command/event/schema」：可用命令仅 `system.getStatus` / `system.getVersion` / `system.shutdown`。
- `ADR-0008` 的传输优先级是 UDS / Windows Named Pipe 优先，loopback 仅受控回退；Windows Named Pipe 在 std 内**没有**客户端 API（需 `windows-sys` 或第三方 crate）。
- I0.1 的父亡检测范式用 Unix `kill(pid, 0)`，Windows 无等价 std 能力。

### 候选方案
1. Windows Named Pipe + 手写帧协议。
2. `127.0.0.1` 临时端口 + 契约 JSON-RPC 2.0 换行分帧（`serde_json` 直依赖）。
3. 子进程 stdout 管道 + 自研 `key=value` 行协议。

### 决策
采用方案 2，并把三处语义一并冻结：
- **通道**：`TcpListener::bind(("127.0.0.1", 0))`（绝不绑定可路由网卡）；每帧一行 UTF-8 JSON，上限 64 KiB；传输外壳 `{"auth":…,"request":CommandEnvelope}` / `{"auth":…,"response":SuccessResponse|ErrorResponse}`，信封本体保持契约原样。
- **鉴权**：Daemon 在 `daemon.json` 发布一次性 token，客户端只放进传输外壳的 `auth`；token 错误一律 `IPC_UNAUTHORIZED`，不回显正确值，比较为定长时间。
- **存活**：`RUNNING` 只在「心跳文件 ≤3000ms **且** 800ms 内 TCP 往返成功」时出现；单靠文件会放过 stale healthy，单靠连接会放过卡死进程。
- **父亡**：Desktop 以 `Stdio::piped()` 持写端，Daemon 阻塞读 stdin，EOF 即退出（`PCR-I1.1-015-003`）。

### 后果
- **正面**：桌面与 Daemon 之间流动的是**契约信封本身**，不是私有格式；`TASK-I1.1-004` 只需把这个通道收编为正式传输，无需推翻重写。锁文件只多一条依赖边、零新增包、零版本变化。
- **负面/限制**：
  - TCP loopback 对同用户进程可达，token 只把风险**降级而非消除**；同一用户会话内仍可读到 `daemon.json`，正式鉴权模型需在 003 另立条目。
  - 本任务**不做**单实例锁、崩溃退避重启与僵尸回收（属 003），所以并发启动两个客户端仍可能拉起两个 Daemon。
  - macOS 未覆盖：仅声明构建配置不被破坏，不得声称 macOS 构建或客户端验证通过。
- **技术陷阱（已固化为注释/测试）**：
  - `Cargo.lock` 会记录每个 package 的依赖列表，因此「声明 `serde_json` 为直接依赖」**不是**字节零变化，而是 `maestro-desktop` 的 `dependencies` 数组多一行；判据必须是「零新增包 / 零版本变化 / 仅一条依赖边」，不能写成「锁文件不变」。
  - `tauri build` 会以 "Patching … with bundle type information: msi" 改写 exe，安装后 exe 的 sha256 与构建产物不同，build identity 必须分列两值。
  - Tauri v2 默认把命令参数按 camelCase 反序列化，snake_case 需 `rename_all = "snake_case"`，否则 `Option<T>` 静默变 `None` 而调用「成功」。

### 收敛路径
`src-tauri/crates/maestro-ipc` 的注释已写明「serialisation lands with the real IPC contract in TASK-I1.1-004」。本 ADR 的通道是它在 004 之前的落点：004 须把 `daemon.rs` 的帧编解码与 `client.rs` 的探活迁入 `maestro-ipc`，而不是让两套协议并列存在。本任务**不改** `maestro-ipc`（不在写范围内）。

### 验证证据
- Rust：`cargo test --manifest-path src-tauri/desktop/Cargo.toml` → 26 passed（runtime 5 / daemon 6 / client 8 / lib 5 / acl 1 / 其他）。
- 前端：`pnpm --dir src test` → 33 unit + 32 component。
- 真实客户端：`CLIENT-TASK-I1.1-015-01..03`（见 `docs/iterations/i1.1/TASK-I1.1-015/evidence/verifier/`）。

## ADR-ACP-001：采用官方 ACP Rust SDK（待用户审核后批准）
- Decision: Rust Adapter 依赖官方 `agent-client-protocol` crate，稳定 v1；SDK 版本精确 pin，Cargo.lock 固定。
- Consequence: 不自研 ACP JSON-RPC/Schema；Domain 不依赖 SDK 类型；Host 能力仍须逐一实测。v2 unstable 默认关闭。

## ADR-LOG-001：三层执行记录（待用户审核后批准）
- Decision: Domain Event 记录状态变化，Execution Journal 记录公开执行活动，Artifact Blob 保存大正文/正式文件。
- Consequence: Journal append-only、Stream 内单调序号、来源幂等、Hash chain；不记录私有思维链。

## ADR-KNOW-001：项目知识必须审核后复用（待用户审核后批准）
- Decision: Knowledge Candidate 经人工/授权审核成为 approved version 后，才能进入默认 Context Pack。
- Consequence: Context Pack 冻结来源版本/Hash、权限过滤和 Token 预算；不引入必需的向量数据库，首期 FTS5。

## I0.1 Spike 结论汇总（ADR-008 / TASK-I0.1-008）
汇总工件：`docs/spikes/i0.1/TASK-I0.1-008/adr/ADR-008-i0.1-conclusions.md`（签署状态：代理汇总已记录 `APPROVED` 2026-12-06，**Tech Lead / Product 正式签字位待人工补签**）；数据源：`docs/spikes/i0.1/TASK-I0.1-008/fixtures/conclusions-matrix.json`。注意与上方 `ADR-0008 本地 IPC` 是不同对象，二者编号不可互换。

| # | Spike | 验证主题 | 能力结论 | 任务级 | 证据来源 |
|---|---|---|---|---|---|
| 1 | TASK-I0.1-001 | macOS x86_64 Tauri Spike Client Harness | `PASS`（Intel x86_64；客户端 Gate 4/4） | `PASS` | `docs/spikes/i0.1/TASK-I0.1-001/evidence/result.json` |
| 2 | TASK-I0.1-002 | IPC transport（Named Pipe / TCP / AF_UNIX） | Named Pipe = `Supported`；跨用户 ACL 拒绝 = `Unknown`(NOT_MEASURED)；帧契约 = `Unsupported`(DEVIATION) | `PASS` | `docs/spikes/i0.1/TASK-I0.1-002/fixtures/transport-decision.json`、`.../SUMMARY.md` |
| 3 | TASK-I0.1-003 | DSH Host Profile（命令/退出码/stdio） | `PASS`；desktop profile = `Unknown`(NOT_MEASURED) | `PASS` | `docs/spikes/i0.1/TASK-I0.1-003/fixtures/host-profile.json`、`.../SUMMARY.md` |
| 4 | TASK-I0.1-004 | ACP 版本协商与能力快照 | v1 协商 = `PASS`；v2-only 语义 = `Unknown`(NOT_TESTED)；`host_verified` = `Unknown`(空数组) | `PASS` | `docs/spikes/i0.1/TASK-I0.1-004/evidence/result.json`、`.../summary.md` |
| 5 | TASK-I0.1-005 | Session 生命周期 | initialize/重启握手 = `Supported`；cancel/close/list = `Unsupported`(-32601)；其余 7 项 `Unknown` | `PASS` | `docs/spikes/i0.1/TASK-I0.1-005/fixtures/capability-matrix.json`（1/3/7） |
| 6 | TASK-I0.1-006 | 多会话并发与事件路由隔离 | 三条均 `Unknown`（0/0/3）；仅请求级隔离 OBSERVED | `PASS` | `docs/spikes/i0.1/TASK-I0.1-006/fixtures/isolation-matrix.json` |
| 7 | TASK-I0.1-007 | Git Worktree 隔离与 Host 权限边界 | worktree 隔离/guard 拒绝 = `PASS`；Host 权限强制 = `Unknown`（15/17 键 unknown） | `PASS` | `docs/spikes/i0.1/TASK-I0.1-007/fixtures/worktree-behavior.json`、`.../host-enforcement-matrix.json` |
| 8 | TASK-I0.1-009 | 跨平台 Harness（Windows x64） | Windows Harness = `PASS`（4/4，含 WebView2 caveat + 1 OS 级 BLOCKED 子步骤）；macOS E2E = `UNSUPPORTED` | `PASS` | `docs/spikes/i0.1/TASK-I0.1-009/evidence/result.json`、`.../SUMMARY.md` |

结论分布（能力条目 24 条）：`Supported` 2 / `PASS` 6 / `Unsupported` 2 / `UNSUPPORTED` 1 / `Unknown` 13。任务级 `PASS` 只表示验证执行闭环完成，**不提升任何能力为 `Supported`**。

### Unknown / Unsupported 与回退（摘要）
| 项 | 结论 | 回退 / 后续条件 |
|---|---|---|
| Apple Silicon | `Unknown` | 首发仅 Intel x86_64；补构建 + 独立客户端 Gate |
| 跨用户 ACL 拒绝（002） | `Unknown` | 在可建第二用户的主机复测；当前只主张 DACL 无 Everyone/Anonymous |
| IPC 帧与 `contracts/ipc.schema.json` 一致 | `Unsupported` | I1.x 迁移 JSON-RPC 2.0 信封，或提 PCR 升契约 |
| desktop profile 可观测性（003） | `Unknown` | 桌面侧探针/产品级观测 |
| ACP v2-only 语义 / `host_verified` 能力 | `Unknown` | v2 默认关闭；真实 session 执行后才可升级 |
| session new/prompt/completion/permission/resume/load（005） | `Unknown` | 凭据可用后复测；以能力门禁进入，resume 每次为新 Attempt |
| cancel / close / list（005） | `Unsupported` | 关闭对应 UX 路径，取消语义改由 Host 确认停止承担 |
| 真实 Session 路由/隔离/Profile 写入边界（006） | `Unknown` | 仅请求级隔离进入 I1.1；真实 session 复测 |
| Host 权限强制（007） | `Unknown` | 按 profile 分级并限制任务类型；不宣称统一强沙箱 |
| macOS 端到端回归（009） | `UNSUPPORTED` | 机 A 派发独立 verifier 归档 `evidence/macos-regression/` |
| Gatekeeper 首启放行 / 公证（001） | `Unknown` / `UNSUPPORTED` | 人工放行实测；如要求公证需补签名资产 |

### I1.1 入口条件（与矩阵 `i1_1_entry_conditions` 一致，6 条）
1. ACP v1 handshake + stdio NDJSON 可作支持基线进入（`docs/spikes/i0.1/TASK-I0.1-004/evidence/result.json`）。
2. Windows Named Pipe（per-user ACL）进入；loopback TCP 仅受控回退（`.../TASK-I0.1-002/fixtures/transport-decision.json`）。
3. DSH Host Profile 契约进入，绑定 `dsh 0.2.2-rc.5`（`.../TASK-I0.1-003/fixtures/host-profile.json`）。
4. Git Worktree 并行隔离与越界拒绝进入（`.../TASK-I0.1-007/fixtures/worktree-behavior.json`）。
5. Session 语义与 v2 仅以 `Unknown` + 能力门禁进入，无默认支持声明（`.../TASK-I0.1-005/fixtures/capability-matrix.json`）。
6. 多会话隔离仅以请求级观测进入，真实 Session 隔离保持 `Unknown`（`.../TASK-I0.1-006/fixtures/isolation-matrix.json`）。

### 验证状态
`TASK-I0.1-008` 自身 `evidence/result.json` 为 `NOT_TESTED`，`CLIENT-TASK-I0.1-008-01..03` 均未执行；`python tests/test_i0_1_evidence.py` 在当前 Head 预期 `exit 1`（仅剩 008 result 与三条场景需 PASS）。该 gate 的转绿必须由独立 `client_operation_verifier` 在真实 001 Harness 执行并归档证据后完成，不得通过改状态绕过。
