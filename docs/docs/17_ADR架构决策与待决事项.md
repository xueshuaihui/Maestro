# ADR-INDEX 架构决策记录与验证门禁

| 属性 | 值 |
|---|---|
| 文档 ID | ADR-INDEX |
| 版本 | 1.2.0 |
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


## ADR-ACP-001：采用官方 ACP Rust SDK（待用户审核后批准）
- Decision: Rust Adapter 依赖官方 `agent-client-protocol` crate，稳定 v1；SDK 版本精确 pin，Cargo.lock 固定。
- Consequence: 不自研 ACP JSON-RPC/Schema；Domain 不依赖 SDK 类型；Host 能力仍须逐一实测。v2 unstable 默认关闭。

## ADR-LOG-001：三层执行记录（待用户审核后批准）
- Decision: Domain Event 记录状态变化，Execution Journal 记录公开执行活动，Artifact Blob 保存大正文/正式文件。
- Consequence: Journal append-only、Stream 内单调序号、来源幂等、Hash chain；不记录私有思维链。

## ADR-KNOW-001：项目知识必须审核后复用（待用户审核后批准）
- Decision: Knowledge Candidate 经人工/授权审核成为 approved version 后，才能进入默认 Context Pack。
- Consequence: Context Pack 冻结来源版本/Hash、权限过滤和 Token 预算；不引入必需的向量数据库，首期 FTS5。
