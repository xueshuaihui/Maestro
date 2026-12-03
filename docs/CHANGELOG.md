# CHANGELOG

## V1.8.2 — 2026-12-03
- 修复新项目错误从 I2.0 启动的问题，明确 PROJECT_BOOTSTRAP → I0.1 → I1.1–I1.8 → V1.0 Gate → I1.9 → I2.0 的顺序。
- 修复根目录 AGENT_EXECUTION_GUIDE 版本过期和 readiness/status 语义混淆：规格完整不等于迭代开放或可领取。
- 新增 `.maestro/project-bootstrap.yaml`，作为新仓库初始化和当前迭代开放状态门禁。
- 新增 Agent 1（初始化/技术负责人）和 Agent 2（独立 Worker）启动指令，并加入每台机器独立的本地 machine_alias 配置模板/Schema 与 Git 忽略规则。
- 将 I0.1 Spike 写入范围从尚未存在的生产目录隔离到 `spikes/i0.1/<TASK-ID>/`，修正各卡测试命令和证据要求。
- 新增 DOC-040，定义 I0.1 Spike 目录、证据格式、任务依赖、DoR 和 I1.1 退出门禁。
- 更新路线图、启动清单、Agent 约束、README、Manifest 和任务/文档校验。

## V1.8.1 — 2026-12-03
- 新增 ACP Host × OS 兼容性测试规范：Mock Agent、Adapter Test Harness、Linux/macOS/Windows CI、真实 Host Smoke、能力状态和证据报告。
- 同步 ACP Adapter 规范、I2.0 阶段门禁、TASK-I2.0-001/009 和测试策略，明确 Mock/CI 结果不得替代真实 Host 验收。

## V1.8.0 — 2026-12-03
- 引入官方 ACP Rust SDK `agent-client-protocol`，稳定 ACP v1 作为生产协议；v2 unstable 默认关闭。
- 新增执行 Journal 三层记录：Domain Event、Execution Journal、Artifact Blob；支持角色/员工/Session/Attempt 全链路关联、每 Stream 单调序号、幂等和 Hash Chain。
- 新增项目研发资产生命周期：Artifact 版本、Issue、Decision/ADR、Knowledge Version、Context Pack。
- 新增 SQLite migration 0004、Schema、IPC commands/events、JSON Schema 和 I2.0 九项任务；统一 128 张任务卡的实现契约字段。
- 明确不采集模型私有思维链；正式知识仅审核通过后进入 Agent Context Pack。

## V1.4.0 基线
- Git-only 跨机器协作与现有 Maestro 产品/工程文档。
