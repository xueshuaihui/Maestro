# AGENT-001 公共研发计划与 Agent 执行约束

| 属性 | 值 |
|---|---|
| 文档 ID | AGENT-001 |
| 文档版本 | 1.0.0 |
| 状态 | Engineering Baseline |
| 面向对象 | 所有参与 Maestro 研发的 Agent、Worker 和人工开发者 |
| 关联文档 | PRD-001、ARC-001..007、PLAN-001、TASK-001、TEST-001、AGENT_EXECUTION_GUIDE.md |

## 0. 全新项目的启动阶段

Maestro 新仓库先经过 `PROJECT_BOOTSTRAP`，再启动 I0.1。PROJECT_BOOTSTRAP 的范围是 Git 仓库/文档基线、默认分支与 PR 规则、工具环境、机器别名、Host 测试条件和 I0.1 Kickoff；它不属于产品迭代，不应在此阶段开发产品功能。

首个产品迭代为 I0.1 技术验证。I1.1–I1.8 构成 V1.0 产品主线；I1.9 负责 Git-only 协作能力真实验收；I2.0 是 V1.0 之后的增强迭代。文档包版本号不得用来推断当前产品开发迭代。

任务 `readiness=ready` 只代表实现契约字段完整。领取任务还必须检查 `.maestro/project-bootstrap.yaml`、当前迭代是否开放、任务 `status=ready`、依赖是否已合并、机器 assignment/Claim 是否有效。

### 0.1 两个 Agent 的启动分工

- Agent 1（Project Bootstrap Lead / Tech Lead）：在第一台机器完成初始化门禁、I0.1 Kickoff、任务 DoR 与第一批人工分配；可并行领取一个独立 Spike，首选 TASK-I0.1-001。它不能替其他 Agent Review 自己的 PR。
- Agent 2（Worker）：在第二台机器独立 Clone；只从已合并的 assignment 文件读取唯一任务，首批建议 TASK-I0.1-002。Agent 2 不负责修改项目公共基线或为自己创建任务分配。
- Agent 1 的 bootstrap PR 合并前，Agent 2 必须保持等待状态；Agent 1 的 I0.1-001 与 Agent 2 的 I0.1-002 通过不同 `spikes/i0.1/<TASK-ID>/` 目录隔离。
- I0.1-004/005/006 必须按 003→004→005→006 的依赖链接力，不能提前并行。

## 1. 本文档的作用

本文件定义公共计划如何保持需求、方案、迭代、任务、代码和测试的一致性。它不是产品需求或架构设计的替代品。Agent 必须同时遵守根目录 `AGENT_EXECUTION_GUIDE.md`；后者是交给外部 Agent 的唯一开工入口。两者冲突时暂停并提交变更请求，不得自行选择较宽松规则。

## 2. 研发追踪链

每个可执行任务必须具备完整追踪链：

`用户目标 → PRD/NFR → UX/Domain → Architecture/ADR → API/Schema/Events → Iteration → Task → Code Commit → Test Evidence → Acceptance`

任务卡必须声明：
- `requirement_refs`：需求/NFR ID 和 PRD 章节；
- `design_refs`：领域、UX、架构、ADR 章节；
- `contract_refs`：API、IPC、Schema、事件契约；
- `iteration`、`depends_on`、`write_scopes`、`exclusive_resources`；
- `test_ids`、`test_commands`、`acceptance_criteria`；
- `out_of_scope`、风险、交付物和回滚策略。

缺少必要引用或验收不可验证的任务只能是 `needs_refinement`，不得进入 Ready。

## 3. 权威文档优先级

1. 已批准 PRD / NFR 与明确的用户决策；
2. 已批准 UX、领域模型和业务规则；
3. 已批准系统架构、ADR 和安全规范；
4. 已发布的 API、IPC、Schema、Event 契约；
5. 迭代章程和任务卡；
6. Agent 的实现建议、注释和临时笔记。

下游文档不得静默覆盖上游约束。若发现冲突，Agent 必须暂停受影响任务，提交 `Plan Change Request`，列出冲突源、影响对象、建议方案、迁移/兼容性和测试影响。只有批准并合并后的修订才生效。

## 4. 计划发布和版本冻结

- 计划、任务卡和关联契约通过 PR 审核合并后才成为公共基线。
- 记录发布 Commit SHA、计划版本和任务规格 SHA-256。
- 任务领取时固定该快照；运行中修改任务卡不得覆盖旧执行快照。
- 变更需求/验收/依赖/写范围时必须提升任务规格版本或 Hash，并重新确认受影响 Claim。
- 只修正错别字且不改变语义时可不重开任务，但仍通过 PR 记录。

## 5. Ready / In Progress / Done 定义

**Ready**：需求来源明确；设计和契约已批准；依赖已完成；任务足够小；写范围明确；没有未解决的关键决策；测试与验收可执行；任务计划已合并；协作 Claim/人工 assignment 可用；且该任务所在迭代已由项目负责人明确打开。`readiness=ready` 是规格完整度，不是本段的 Ready 状态。

**In Progress**：远程 Claim 已成功；Preflight 通过；本地分支/Worktree 独立；任务规格 Hash 与 Claim 一致；Agent 已记录当前基线。

**Done**：实现已进入受保护默认分支；所有必需 CI、测试、Review、验收证据通过；关联文档和追踪矩阵更新；Claim 状态已完成。仅本地完成、仅 PR 创建或仅 Agent 自述均不算 Done。

## 6. Agent 执行纪律

- 一次只执行一个明确领取的任务；一个 Worker 可有多个实例，但每个实例必须独立 Claim 和 Worktree。
- 严格遵守任务卡 `scope` / `out_of_scope` 和 `write_scopes`。
- 不得自行增加需求、删减验收、改变 API 或 Schema 契约。
- 不得跳过依赖、测试、Review 或 Git 基线检查。
- 不得把未经合并的上游 PR 当成依赖已完成。
- 不得修改其他 Agent 的任务分支或协作 Claim。
- 发现任务不完整、设计矛盾、测试无法运行、文件范围冲突时标记 Blocked，提交证据和建议，不得猜测继续。
- 任务完成时提交实施报告、变更文件、Commit SHA、测试命令/结果、已知问题和文档追踪更新。

## 7. 迭代闭环

每次迭代必须按以下顺序执行：

1. 迭代 Kickoff：确认目标、范围、容量、依赖、风险和退出条件；
2. Plan Freeze：发布本轮任务卡、契约和任务规格 Hash；
3. Claim：按 ARC-007 领取；
4. Preflight：同步远程、检查依赖和基线；
5. Implement：隔离分支/Worktree 开发；
6. Verify：本地测试、CI、代码审查和契约追踪；
7. Integrate：更新最新默认分支并通过串行/Merge Queue 合并；
8. Accept：核验验收证据并更新任务状态；
9. Review：复盘未完成项、风险、技术债和下一迭代输入；
10. Publish：迭代总结及下一迭代计划通过 PR 合并。

禁止先让 Agent 自由开发，再事后补写需求、任务和验收标准。

## 8. 迭代变更控制

迭代中新增工作必须先登记变更请求，说明来源、价值、优先级、估算、依赖、范围影响、是否挤占既有承诺。由产品负责人/技术负责人批准后更新 Plan 和任务目录。Agent 不得把“顺手重构”“发现可以优化”扩张为当前任务内容。

## 9. 完成报告模板

```markdown
## Task Completion Report
- Task ID:
- Claim ID / Epoch:
- Plan Commit:
- Task Spec Hash:
- Base Commit:
- Head Commit:
- PR/MR:
- Changed Files:
- Tests (command / exit code / result):
- Requirement and Design Traceability:
- Known Issues / Follow-ups:
- Documentation Updated:
```

## 10. 违规处理

违反领取、范围、基线或验收规则的提交不得合并。若 Agent 已产生代码，保留分支和证据，标记 Blocked/Needs Rework，由负责人决定修复、拆分或废弃；不得通过改写任务历史掩盖偏差。


## V1.8.0 项目资产与执行记录约束
每个 Work Item 必须建立 Artifact provenance 链：PRD Revision → Architecture/ADR → Iteration/Task Spec → Implementation Report/Commit → QA Report/Defect → Release/Retro → Knowledge Candidate/Approved Version。每个 Agent Attempt 必须写入 Execution Journal，并关联 Role Version、Employee、Employee Session、Assignment、Attempt、Adapter/Host Session。Agent 不得只在对话中交付方案或结果；必须登记 Artifact Revision。默认 Context Pack 仅包含已批准且权限匹配的 Artifact/Decision/Knowledge 版本。
