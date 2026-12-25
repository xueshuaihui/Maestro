# 用例库索引（PROC-002）

> 本文件由 `scripts/case_lint.py --write` 生成，请勿手工编辑。

- 用例簇：73
- 场景：330
- 需求覆盖：132/132（未覆盖 0）
- 自动化分层：{'integration': 228, 'contract': 48, 'client': 32, 'manual': 13, 'e2e': 7, 'unit': 2}
- 场景类型：{'happy': 110, 'error': 30, 'boundary': 78, 'state': 39, 'recovery': 29, 'concurrency': 18, 'permission': 22, 'nfr': 4}
- 状态：{'red': 282, 'green': 48}

## 用例簇

| 簇 | 标题 | 域 | 页面 | 层级 | 场景数 | 需求 |
| --- | --- | --- | --- | --- | --- | --- |
| TC-018 | Artifact 交接与输出契约 | artifact | P16 | B | 5 | PRD-ART-001, PRD-HO-001 |
| TC-076 | Artifact Revision 生命周期与 Blob 崩溃一致性 | artifact | P25 | A | 4 | FR-ASSET-001 |
| TC-006 | 资产快照与新版本不改变历史 Revision | asset | P03 | B | 4 | PRD-WI-002, PRD-TEAM-001, PRD-WF-001 |
| TC-007 | Employee 档案的字段隔离 | asset | P08 | B | 3 | PRD-EMP-001 |
| TC-008 | 团队库与团队编辑器的边界 | asset | P04 | B | 5 | PRD-TEAM-001, PRD-TEAM-002 |
| TC-121 | 团队编辑器三步编辑与主备优先级 | asset | P05 | B | 5 | PRD-TEAM-001, PRD-TEAM-002 |
| TC-130 | 资产版本 deprecated 与替代链 | asset | P04 | A | 6 | PRD-TEAM-001, PRD-WF-001 |
| TC-023 | 人工审批节点：通过、拒绝与无 Agent 会话 | crosscut | P22 | B | 3 | PRD-APR-001 |
| TC-036 | 路径穿越、命令注入与越界访问 | crosscut | P17 | A | 3 | NFR-SEC-001, NFR-SEC-002, NFR-SEC-003 |
| TC-038 | 秘密脱敏：token、env 与私有推理不落盘 | crosscut | P13 | A | 3 | NFR-PRIV-001 |
| TC-051 | 设计系统在页面间的一致性 | crosscut | P00 | B | 4 | PRD-UI-001, PRD-UI-002, PRD-UI-003, PRD-UI-004, PRD-UI-005, ITER2-NFR-06 |
| TC-064 | ACP v1 协商、进程隔离与 resume 能力 | crosscut | P14 | A | 3 | FR-ACP-001, FR-ACP-003 |
| TC-065 | ACP 事件映射、accepted/completed 与取消竞态 | crosscut | P14 | A | 4 | FR-ACP-002, FR-ACP-004 |
| TC-078 | Issue 与 Decision 的审批与不可篡改 | crosscut | P26 | B | 3 | FR-ISSUE-001, FR-DECISION-001 |
| TC-079 | Knowledge 审批门与作用域隔离 | crosscut | P28 | A | 4 | FR-KNOWLEDGE-001 |
| TC-081 | Context Pack 的可重现性 | crosscut | P29 | B | 4 | FR-CONTEXT-001 |
| TC-120 | Decision 与 ADR 登记册 | crosscut | P27 | B | 3 | FR-DECISION-001 |
| TC-126 | Issue 中心列表、九类动作与 Defect 分列 | crosscut | P26 | B | 4 | FR-ISSUE-001 |
| TC-142 | 会话转录的保留口径与同行会话的隔离 | crosscut | P14 | A | 5 | ITER2-FR-SES-01, ITER2-FR-SES-02, ITER2-FR-SES-03, ITER2-FR-SES-04, ITER2-FR-SES-05, ITER2-FR-SES-06, ITER2-NFR-03, ITER2-NFR-04 |
| TC-143 | 知识候选准入、失效传播与模板化复用 | crosscut | P28 | A | 4 | ITER2-FR-KNO-01, ITER2-FR-KNO-02, ITER2-FR-KNO-03, ITER2-FR-KNO-04, ITER2-FR-KNO-05, ITER2-FR-KNO-06, ITER2-NFR-05 |
| TC-019 | QA 缺陷创建与缺陷绑定 | defect | P21 | B | 3 | PRD-QA-001, PRD-QA-002 |
| TC-020 | Rework Cycle：新一轮节点任务与 Attempt | defect | P21 | B | 3 | PRD-REWORK-001, PRD-REWORK-002 |
| TC-021 | 返工多轮、超限与升级 | defect | P21 | B | 3 | PRD-REWORK-002, PRD-REWORK-003 |
| TC-119 | 缺陷与返工管理界面 | defect | P21 | A | 5 | PRD-QA-002, PRD-REWORK-002 |
| TC-011 | Prepared Assignment 可改，但不创建会话 | dispatch | P12 | B | 4 | PRD-ASG-001, PRD-SES-003 |
| TC-012 | Preflight/Start 锁定后 Assignment 不可原地覆盖 | dispatch | P11 | B | 4 | PRD-ASG-002 |
| TC-013 | Agent Session 按需创建与 Host Binding 隔离 | dispatch | P14 | A | 5 | PRD-SES-001, PRD-SES-002 |
| TC-025 | Daemon 重启恢复、取消与租约崩溃窗口 | dispatch | P15 | A | 5 | PRD-REC-001, PRD-REC-002, PRD-REC-003, PRD-REC-004 |
| TC-026 | Dispatch 幂等与结果未知处理 | dispatch | P14 | A | 4 | PRD-DSP-001, PRD-DSP-002 |
| TC-123 | 节点分配面板：候选、会话计划与两种保存 | dispatch | P12 | A | 6 | PRD-ASG-001, PRD-ASG-002, PRD-SES-001 |
| TC-125 | 运行队列与人工干预的七个队列 | dispatch | P22 | A | 6 | PRD-DSP-001, PRD-DSP-002, PRD-REC-003 |
| TC-131 | Node Task 的 skipped 分支与重放 | dispatch | P11 | A | 6 | PRD-DSP-001, PRD-WF-001 |
| TC-141 | 本机 CLI 执行器目录、按能力自动解析与四粒度切换、重派代价与终态 | dispatch | P15 | A | 6 | ITER2-FR-EXE-01, ITER2-FR-EXE-02, ITER2-FR-EXE-03, ITER2-FR-EXE-04, ITER2-FR-EXE-05, ITER2-NFR-02, ITER2-NFR-05 |
| TC-046 | 通知 Inbox 的持久化、幂等与降级 | notification | P23 | B | 5 | PRD-NOT-001, PRD-NOT-002, PRD-NOT-003, NFR-OBS-003 |
| TC-127 | 通知中心聚合、过滤与批量操作 | notification | P23 | B | 5 | PRD-NOT-001, PRD-NOT-002 |
| TC-024 | 事件补拉、重复事件与投影一致性 | observability | P16 | A | 4 | PRD-EVT-001, PRD-OBS-001, PRD-OBS-002, NFR-OBS-001 |
| TC-070 | Journal：append-only、并发序与哈希链 | observability | P24 | A | 4 | FR-LOG-001, FR-LOG-002 |
| TC-082 | Workflow Journal 集成与 Handoff 来源追溯 | observability | P25 | B | 3 | FR-ASSET-002 |
| TC-084 | 执行时间线与资产审核界面 | observability | P24 | B | 4 | FR-UI-ASSET-001, FR-UI-LOG-001 |
| TC-122 | 执行中心 Run 列表与四类节点计数 | observability | P10 | B | 4 | PRD-RUN-001, PRD-RUN-002 |
| TC-124 | 员工执行活动面板与五类宿主事件 | observability | P13 | A | 5 | PRD-SES-002, NFR-PRIV-001 |
| TC-009 | 角色覆盖不足时预检阻断确认 | planning | P02 | B | 4 | PRD-PLAN-001, PRD-ROLE-001 |
| TC-010 | 同一员工被并行节点占用时的提示与租约 | planning | P02 | B | 4 | PRD-PLAN-002, PRD-ASG-001 |
| TC-116 | 研发迭代看板与退出条件 | planning | P18 | B | 4 | PRD-PLAN-001, PRD-PLAN-002 |
| TC-117 | 开发任务看板状态机与 Claim 语义 | planning | P19 | B | 5 | PRD-DEV-001, PRD-DEV-004 |
| TC-129 | 资产失效与跨 Work Item 并发 | planning | P22 | A | 5 | PRD-EMP-001, PRD-ASG-001, PRD-DSP-001 |
| TC-140 | 一句话开工与一句话修订（含 10 秒撤回与高级编辑降级） | planning | P02 | A | 5 | ITER2-FR-UX-01, ITER2-FR-UX-02, ITER2-FR-UX-03, ITER2-FR-UX-04, ITER2-FR-UX-05, ITER2-FR-UX-06, ITER2-FR-UX-07, ITER2-FR-UX-08, ITER2-NFR-01, ITER2-NFR-04, ITER2-NFR-07 |
| TC-035 | 数据库迁移：备份、原子升级与引用回填 | release | none | A | 4 | NFR-REL-001, NFR-REL-002, NFR-DATA-001, ITER2-NFR-08 |
| TC-045 | 开源合规交付物：SBOM、许可证与 NOTICE | release | none | B | 3 | NFR-MAINT-001 |
| TC-087 | 导出清单校验与保留策略安全 | release | none | A | 3 | NFR-PRIVACY-001, FR-EXPORT-001 |
| TC-001 | 冷启动自动扫描与不阻塞主窗口 | startup | P00 | B | 5 | PRD-CLI-001, PRD-CLI-008, NFR-PERF-001, NFR-PERF-002 |
| TC-002 | 多来源发现、开放式签名与四类资源分类 | startup | P00 | B | 5 | PRD-CLI-002, PRD-CLI-003, PRD-CLI-004 |
| TC-003 | 五层状态分离与不可执行客户端如实呈现 | startup | P00 | B | 5 | PRD-CLI-009, PRD-CLI-010 |
| TC-004 | Registry 持久化与扫描后的可执行操作集 | startup | P00 | B | 5 | PRD-CLI-005, PRD-CLI-006, PRD-CLI-007 |
| TC-110 | 需求工作台：计数、列表与入口 | workbench | P01 | B | 5 | PRD-WI-001, PRD-PROJ-001 |
| TC-111 | Project 与 Repository 管理 | workbench | P17 | B | 4 | PRD-PROJ-002 |
| TC-114 | 员工档案与运行态汇总 | workbench | P08 | B | 3 | PRD-EMP-001, PRD-TEAM-001 |
| TC-016 | DAG 依赖、就绪解锁与失败阻断 | workflow | P11 | B | 5 | PRD-RUN-001, PRD-RUN-002, PRD-WF-002, PRD-WF-003 |
| TC-112 | 工作流库卡片与发布状态 | workflow | P06 | B | 5 | PRD-WF-001, PRD-WF-003 |
| TC-113 | 工作流编辑器画布与节点约束 | workflow | P07 | A | 4 | PRD-WF-002, PRD-WF-003 |
| TC-115 | 角色库定义与三方引用一致性 | workflow | P09 | A | 4 | PRD-ROLE-001, PRD-TEAM-002 |
| TC-132 | A 需求驱动内置工作流 | workflow | P06 | B | 9 | PRD-WFW-001 |
| TC-133 | B 用例驱动内置工作流 | workflow | P06 | B | 6 | PRD-WFW-002 |
| TC-134 | C 问题驱动内置工作流 | workflow | P06 | B | 6 | PRD-WFW-003 |
| TC-135 | D 合规与技术债内置工作流 | workflow | P06 | B | 5 | PRD-WFW-004 |
| TC-136 | 内置工作流只读与采纳 | workflow | P06 | B | 5 | PRD-WFW-005 |
| TC-137 | 内置岗位与工作流联动 | workflow | P07 | A | 6 | PRD-WFW-006 |
| TC-138 | 门禁判定引擎与接管点 | workflow | P11 | A | 6 | PRD-WFW-007 |
| TC-139 | 工作流库并发与断连恢复 | workflow | P06 | B | 5 | PRD-WFW-008 |
| TC-005 | 新建需求五步向导与四种 Team/Workflow 组合 | workitem | P02 | B | 6 | PRD-WI-003, PRD-WF-001, PRD-TEAM-001 |
| TC-128 | Work Item 生命周期九态与非法迁移 | workitem | P03 | A | 6 | PRD-WI-001, PRD-WI-002, PRD-WI-003 |
| TC-017 | 并行开发任务的 Worktree、租约与依赖 | workspace | P20 | A | 5 | PRD-DEV-001, PRD-DEV-002, PRD-DEV-003, PRD-DEV-004, PRD-DEV-005, PRD-DEV-006, PRD-DEV-007 |
| TC-118 | 代码工作区面板与集成前置确认 | workspace | P20 | A | 5 | PRD-DEV-006, PRD-DEV-007 |

## 页面覆盖

| 页面 | 场景 | 状态探针 | 主流程 | 异常 |
| --- | --- | --- | --- | --- |
| P00 | 24 | 1 | 8 | 5 |
| P01 | 5 | 1 | 3 | 0 |
| P02 | 19 | 2 | 8 | 4 |
| P03 | 10 | 2 | 3 | 1 |
| P04 | 11 | 2 | 3 | 1 |
| P05 | 5 | 1 | 2 | 0 |
| P06 | 41 | 2 | 9 | 13 |
| P07 | 10 | 1 | 3 | 2 |
| P08 | 6 | 1 | 2 | 1 |
| P09 | 4 | 1 | 1 | 0 |
| P10 | 4 | 1 | 2 | 0 |
| P11 | 21 | 3 | 4 | 6 |
| P12 | 10 | 1 | 4 | 2 |
| P13 | 8 | 1 | 3 | 2 |
| P14 | 21 | 2 | 7 | 4 |
| P15 | 11 | 1 | 4 | 3 |
| P16 | 9 | 1 | 3 | 2 |
| P17 | 7 | 1 | 2 | 1 |
| P18 | 4 | 1 | 1 | 0 |
| P19 | 5 | 1 | 3 | 0 |
| P20 | 10 | 1 | 4 | 1 |
| P21 | 14 | 1 | 7 | 1 |
| P22 | 14 | 2 | 4 | 3 |
| P23 | 10 | 1 | 3 | 1 |
| P24 | 8 | 1 | 3 | 1 |
| P25 | 7 | 1 | 3 | 2 |
| P26 | 7 | 1 | 2 | 0 |
| P27 | 3 | 1 | 1 | 0 |
| P28 | 8 | 2 | 3 | 0 |
| P29 | 4 | 1 | 1 | 0 |
