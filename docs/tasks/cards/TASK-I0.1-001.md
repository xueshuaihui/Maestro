# TASK-I0.1-001 — Tauri v2 桌面壳与首发 OS 行为验证

| 属性 | 值 |
|---|---|
| 迭代 | I0.1 |
| 优先级 | P0 |
| 领域 | Desktop |
| 负责角色 | Desktop |
| 验收角色 | Tech Lead |
| 建议估点 | 3 SP（Kickoff 重新估算） |
| 状态 | in_progress |
| 依赖 | 无 |
| 测试 | TC-043 |

## 目标
Tauri v2 桌面壳与首发 OS 行为验证 的目标是为 Maestro V1.0 提供可验收的端到端能力，不以单纯提交代码作为完成标准。

## 实现范围
验证主窗口启动/关闭、系统托盘、自动启动 Daemon、应用显式退出和活动任务保护提示；同时验证 Tauri Notification Plugin/平台 Adapter 的依赖、权限和点击回调能力。

## 交付物
可运行 Spike、平台行为矩阵和录屏/日志。

## 验收标准
目标 OS 上安装运行通过；窗口关闭/退出行为可复现；通知权限查询/请求/发送、点击回调和拒绝权限降级可复现；目标 OS 与限制写入 ADR。

## 测试要求
实现对应测试：TC-043。测试必须覆盖成功路径和至少一个关键失败/冲突路径；结果写入该迭代 session 记录。

## 完成定义
- 对应实现与 `contracts/` / `docs/` 契约一致。
- 需要数据库变更时提交 migration 和升级测试。
- 日志携带 correlation_id，禁止记录密钥和私有推理内容。
- PR 链接该 Task ID，责任 reviewer 通过。
- 更新任务状态、追踪矩阵和实际测试证据。

## 关联权威文档
- `docs/02_产品需求规格说明书.md`
- `docs/04_领域模型与业务规则.md`
- `docs/14_开发任务拆分与依赖.md`
- `docs/15_测试策略与验收计划.md`
- `docs/03_信息架构与页面交互规格.md`
- `docs/24_前端技术架构与实现规范.md`

- `docs/40_I0.1_技术Spike执行与证据规范.md`

## 关联机器契约
- `contracts/traceability.csv`
- `contracts/commands.yaml`
- `contracts/events.yaml`
- `contracts/ipc.schema.json`

## Definition of Ready
- 依赖任务已验收，或迭代负责人记录了明确的并行/临时 Mock 决策。
- 本任务的输入、输出、边界和验收条件已由负责人与验收角色确认。
- 需修改的 JSON Schema / SQL / command / event 已有明确版本与兼容策略。
- 测试环境、fixture、测试数据和本地权限已准备。
- 如实现范围改变数据模型或行为语义，先创建 ADR/Revision，再开始代码修改。

## 评审交付要求
- Pull Request 标题或描述引用本 Task ID。
- PR 描述列出实际修改模块、迁移/契约变更、测试命令及结果、已知限制。
- Reviewer 按本卡验收条件逐条勾选；未通过项不得以“代码已合并”视为完成。


## Implementation Contract（与 tasks.yaml 同步）

**Readiness:** `ready`

### Write Scopes
- `spikes/i0.1/TASK-I0.1-001/`
### Test Commands
```bash
pnpm --dir spikes/i0.1/TASK-I0.1-001 test
pnpm --dir spikes/i0.1/TASK-I0.1-001 lint
pnpm --dir spikes/i0.1/TASK-I0.1-001 typecheck
```


### Implementation Steps
1. 读取本卡引用的需求/设计/契约，并将实现目标限定为：验证主窗口启动/关闭、系统托盘、自动启动 Daemon、应用显式退出和活动任务保护提示。
2. 在声明的写入路径内实现：可运行 Spike、平台行为矩阵和录屏/日志。
3. 按验收条件逐条实现和自检：目标 OS 上安装运行通过；窗口关闭/退出行为可复现；目标 OS 与限制写入 ADR。
4. 为测试 ID TC-043 增加成功、失败、边界和恢复测试
5. 若涉及 Schema/IPC/Event/Artifact，先更新契约和 migration，再实现 Repository/Service/Handler/UI
6. 运行本卡 test_commands，记录每条命令 exit code、测试 ID 和证据引用

### Failure Cases
- 输入/状态不满足前置条件时拒绝执行并返回稳定错误码
- 重复命令/事件不得重复产生副作用（幂等）
- 权限不足、依赖未完成或资源冲突必须阻止状态推进
- 进程/Daemon 中断后保留检查点和历史记录，不覆盖已有结果

### Design References
- `docs/02_产品需求规格说明书.md`
- `docs/04_领域模型与业务规则.md`
- `docs/14_开发任务拆分与依赖.md`
- `docs/15_测试策略与验收计划.md`
- `docs/03_信息架构与页面交互规格.md`
- `docs/24_前端技术架构与实现规范.md`

### Contract References
- `contracts/traceability.csv`
- `contracts/commands.yaml`
- `contracts/events.yaml`
- `contracts/ipc.schema.json`

## DoR 评审记录

| 字段 | 值 |
|---|---|
| 评审日期 | 2026-12-03 |
| 评审人 | 项目维护者（人工审核）+ Agent 1（I0.1 迭代负责人 / Tech Lead） |
| 结论 | ready（由 ready_for_refinement 在 I0.1 Kickoff 后更新） |
| 范围与写范围 | 仅 `spikes/i0.1/TASK-I0.1-001/`；不创建 `src/`、`src-tauri/` 生产代码 |
| 验收与测试 | TC-043 可执行；验收条件限定为首发 OS 实测行为 + 平台限制写入 ADR |
| 环境前置 | Rust 1.100.1 / Node 22.23.4 / pnpm 12.26.0 已就绪；Tauri CLI 由 Spike 内 project-local 依赖安装；WebView2 行为必须实测，未实测项记为 NOT_TESTED，不得写成 PASS |
| 结论限制 | 目标 OS 仅为 Windows 11（26200）；macOS/Linux 在本轮为 NOT_TESTED |
