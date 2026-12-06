# PLAN-002 迭代会话与 Sprint 章程

| 属性 | 值 |
|---|---|
| 文档 ID | PLAN-002 |
| 文档版本 | 1.2.0 |
| 状态 | Engineering Baseline |
| 责任角色 | 产品负责人 / 技术负责人 |
| 适用产品版本 | Maestro V1.0 |
| 最后更新 | 2026-12-02 |
| 关联文档 | DOC-000、PLAN-001、TASK-001 |

## 1. 每个迭代固定流程
Kickoff → Backlog Refinement → 接口/Schema/UX Freeze → Daily Async Notes → Review/Demo → Retrospective。所有真实会议内容记录在 `docs/iterations/*-session.md`；空白模板不伪造结论。

## 2. 进入条件
任务有唯一 ID；目标、范围和非目标清楚；前置依赖完成；API/DB/UX 契约可用；验收和测试明确；估点与团队容量匹配；未知外部能力已经拆成 Spike。

## 3. 退出条件
本迭代 P0 任务通过；CI、migration、contract tests 通过；人工 Demo 有证据；无未解释 Critical/Blocker；未完成任务回到后续迭代并说明原因；文档、追踪矩阵和 Release Notes 同步。

## 4. 任务分配原则
按端到端价值切片，不按前后端孤立墙式切分。一个任务卡有一个直接负责角色和一个验收责任角色；具体人员、估点和日期在 Kickoff 填写。所有任务以 `docs/tasks/tasks.yaml` 为机器可读权威。

## 5. 迭代索引

全新仓库启动顺序：PROJECT_BOOTSTRAP（非产品迭代）→ I0.1 → I1.1–I1.8 → V1.0 Release Gate → I1.9 → I2.0。I2.0 是增强迭代，不是首次开发入口。`readiness=ready` 不能替代迭代开放状态和任务生命周期 `status=ready`。


I0.1 技术验证；I1.1 客户端/Daemon/CLI Scan；I1.2 ACP Adapter/DSH；I1.3 领域/资产/项目；I1.4 Work Item/Execution Plan；I1.5 Runtime/Assignment/Session；I1.6 Artifact/Event/Worktree；I1.7 研发任务/QA/Rework；I1.8 Recovery/Security/Release。

## 6. 会议记录规范
每份会话记录包含日期、参与角色、任务 owner、演示/PR/Commit、测试证据、已接受和未接受决策、ADR、风险和行动项。只有负责人签署并更新 ADR 的结论才能变更产品或架构基线。


## V1.9.2 强制迭代验证策略
每个开发任务在合并前必须通过独立 Client Operation Verifier 的真实桌面客户端 GUI 场景验证；每次修复产生新 Head SHA 后，必须重跑完整必需验证矩阵。每个迭代退出还必须对最新集成候选客户端执行真实 Demo/Smoke/Regression。没有任务级 Client Report 或迭代级 Client Demo 证据，不得将迭代标记 Done。规范见 DOC-044。
