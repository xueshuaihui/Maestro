# REPLAN 会话记录 — D-RPLAN-001 项目暂停与 MVP-first 重排

| 属性 | 值 |
|---|---|
| 文档 ID | REPLAN-SESSION-2026-12-16 |
| 决策编号 | D-RPLAN-001 |
| 日期 | 2026-12-16 |
| 参与角色 | 项目维护者（决策）、产品/技术负责人（记录） |
| 状态 | 维护者已批准，已落地 |
| 基线 Commit | afa8f74 |

## 1. 背景与问题
维护者指出项目节奏不对：长期停留在文档、契约版本、用例库、harness 性能与文档一致性工作，没有可运行的 MVP 产出。停滞根因是把重流程（六门全绿、独立 CR/QA/ClientVerifier、360 条 GUI 场景、每次新 SHA 全量重跑）当成开工前置条件，导致"一直在准备，一直没有进展"。

核查事实（2026-12-16）：
- 文档版本 V1.11.3，README 仍标注"尚未代表产品代码已实现"。
- 近两周提交几乎全为契约/用例/证据/性能优化，无可运行客户功能。
- 代码仍是骨架：7 个 Rust crate 骨架 + 单测，前端仅 `build.ts` 值对象，无页面、无可运行桌面壳。
- 协作协议 D-3 长期 DEFERRED（`collaboration_enabled=false`），控制器卡在 BLOCKED，I1.1 停在 kickoff。

## 2. 决策（维护者指令）
1. **暂停项目**：立即停止当前 I1.1 迭代推进；不再从旧 task_pool 领取任务、不再创建新功能分支。状态落在 `.maestro/project-bootstrap.yaml` 的 `active_iteration_status: paused`（`docs/12` 中路径为 `.maestro/project-bootstrap.yaml`）。
2. **切换节奏**：从"文档先行 + 重门禁"改为"快速 MVP → 在其上快速功能迭代"。
3. **MVP 范围**：窄闭环 + 持久化（7 项，见 `docs/12` §1）——可启动桌面壳、扫描到 ≥1 个本机 CLI、UI 建需求、真实分发执行一次、回收结果、最简三态看板、SQLite 持久化重启恢复。
4. **重排规划与排期**：改写 PLAN-001（`docs/12`）与 PLAN-002（`docs/13`）为 MVP-first 版本；M0 按天排期（2026-12-16 起），M1–M3 快速功能迭代按周排期。
5. **保留资产**：I0.1 Spike、代码骨架、契约、用例库、证据全部保留，作为 M0/M1 取材库；不删除、不重写。
6. **暂停重流程**：M0–M3 期间以 PLAN-002 v2.0.0 轻量 3 步流程（构建 + 真实客户端演示 + 冒烟回归）替代六门全绿；恢复须另立维护者决策。

## 3. 已接受的决策
- D-RPLAN-001-A：新主线为 `PROJECT_BOOTSTRAP → I0.1 → M0 → M1 → M2 → M3 → V1.0 → I1.9 → I2.0`。
- D-RPLAN-001-B：I1.1–I1.8 降级为 backlog 功能池，不再作为排期主线；其内容按"能否在 MVP 上验证"由 M1 起挑选。
- D-RPLAN-001-C：真实客户端演示保留为不可替代底线；只砍分角色、全量重跑与逐条 AC 映射，不砍"能跑能看"。

## 4. 未接受 / 明确不做
- 不在本轮重写契约、用例库、128 张任务卡或 360 条 GUI 场景（成本过高且不是当前瓶颈）。
- 不删除 I1.1 的进行中任务与证据（保留为取材库）。
- 不恢复多机协作协议（I1.9 仍在 V1.0 之后）。

## 5. 已落地变更清单
| 文件 | 变更 |
|---|---|
| `.maestro/project-bootstrap.yaml` | `active_iteration_status: paused`；新增 D-RPLAN-001 决策说明 note |
| `.maestro/schemas/project-bootstrap.schema.json` | `active_iteration_status` 枚举新增 `paused` |
| `docs/12_迭代路线图与里程碑.md` | 重写为 PLAN-001 v2.0.0：新主线、M0 七项、按天排期、M1–M3 周排期；旧路线存档保留 |
| `docs/13_迭代会话与Sprint章程.md` | 重写为 PLAN-002 v2.0.0：轻量 3 步流程，替代六门全绿 |
| `docs/iterations/REPLAN-2026-12-16-session.md` | 本记录（新建） |
| `CHANGELOG.md` | 新增 V1.12.0 条目 |
| `docs/SHA256SUMS.txt` | 重算受影响文档校验和 |

## 6. 行动项
- [x] 暂停 I1.1，写入 bootstrap 状态与 schema
- [x] 改写 PLAN-001 / PLAN-002
- [x] 记录 D-RPLAN-001 决策
- [ ] M0 D2 起按 PLAN-001 §2 逐日推进，每天留演示证据
- [ ] M0 退出时逐条核验 7 项能力并冻结 M1 排期

## 7. 风险与恢复
- 风险：重流程条款仍散落在 `AGENT_EXECUTION_GUIDE`、`docs/41`–`47`，可能与轻量流程并存造成执行者困惑。缓解：PLAN-002 §0 明确"以本章程为准"，恢复须另立决策。
- 恢复条件：仅当维护者签署新决策，才把 `active_iteration_status` 从 `paused` 改回并恢复重流程。
