# 归档说明 · 2026-12-25

本目录保存被新版取代的设计原件与被替换的交互原型，只作沿革参考，不再作为实现依据。

## 归档内容

| 文件 | 原位置 | 归档原因 | 取代者 |
|---|---|---|---|
| `50_需求到开工的两式交互方案.md`（v0.1.6） | `docs/` | 设计已并入新版迭代需求 | `docs/52_迭代需求_V2.0.md` |
| `51_会话记录与知识沉淀设计.md`（v0.1.0） | `docs/` | 设计已并入新版迭代需求与技术方案 | `docs/52`、`docs/53` |
| `maestro_v3_2_prototype.html`（V3.2，P00–P16） | `docs/prototype/` | 被整合原型取代 | `docs/prototype/maestro_v5_demo.html` |
| `maestro_v3_3_supplemental_pages.html`（P17–P29） | `docs/prototype/` | 同上 | 同上 |
| `maestro_ux002_launch.html`（UX-002 双式原型） | `docs/prototype/` | 同上 | 同上 |
| `maestro_v4_integrated.html`（V4.0 整合原型） | `docs/prototype/` | 被 V5 取代（V5 增加 7 步演示路线与会话→知识沉淀） | 同上 |

## 本次**未**归档的内容及原因

这些不是"忘了清"，而是被机器契约或项目留存策略硬引用，归档会直接让守卫变红、审计链断裂：

| 对象 | 引用方 | 说明 |
|---|---|---|
| `docs/tasks/tasks.yaml` + `tasks/cards/`（132 任务 / 132 卡） | `tests/test_document_contracts.py`（一对一校验、依赖环、验收与测试映射） | 任务图谱是计划权威，删掉等于丢失全部任务状态与领取记录 |
| `docs/03`（P00–P29 页面规格） | 同上（页面编号必须恰好 P00–P29）、`scripts/case_lint.py`（页面状态覆盖） | 新增页面复用既有 P 编号，不新增编号 |
| `docs/15`（TC 编号来源） | 同上（任务测试映射、追溯矩阵） | 用例编号是追溯矩阵的外键 |
| `cases/**`（69 簇 / 310 场景 / 99 需求覆盖） | `tests/test_case_library.py`、`scripts/case_lint.py`、`scripts/case_map.py` | 属 PROSE-002 留存策略的不可删除资产 |
| `contracts/**`、`migrations/**` | 全部守卫与运行时 | 契约与迁移是唯一权威 |
| ~~`docs/spikes/**`、`docs/iterations/**`~~ | ~~`scripts/docs_lifecycle.py` 明示的不可删留存清单（证据与迭代记录）~~ | **2026-12-26 已废止该口径**：两份历史流水已压缩进 `docs/54` 并移出工作树，见下节 |

## 2026-12-26 二次归档：历史沉积压缩

上一节「本次**未**归档的内容」里最后一行（`docs/spikes/**`、`docs/iterations/**` 作为"不可删留存清单"）已被本节取代——那套"原始操作记录在库内长期留存"的策略经负责人评审后废止（治理变更见 `docs/00` §8）。

| 项 | 值 |
|---|---|
| 清理范围 | `docs/spikes/**` 与 `docs/iterations/**`（两者均为历史流水：spike 验证载荷、迭代会话与任务证据） |
| 删除前提交 | `f932132b0421000f5e6b288e4d7e2617207135ac`（原始证据的唯一取回凭据） |
| 删除规模 | 2169 文件 / 约 194 MB（spikes 953 文件 166 MB + iterations 1216 文件 28 MB）；`docs/` 由 202 MB / 2404 文件降到约 2–3 MB |
| 结论承接 | `docs/54_版本历史压缩总结_V1.1-V2.0.md`（版本时间线、逐任务与逐 spike 结论、ADR 汇总、教训与返工、清理记录） |
| 取回方式 | `git show f932132b:docs/spikes/i0.1/TASK-I0.1-002/adr/ADR-SPIKE-002-transport.md`（把路径换成目标文件） |
| 删除原因 | 21 万行级历史流水在一次文档治理评审中被判定为检索噪声：读者要的是结论与理由，不是构建日志；库内体积也压到无法整库检索 |
| 决策人 | 项目负责人（口令：「删除历史沉积 + 抽离整个版本的压缩总结」） |

**本次清理中未压缩、改为单独特留的两份台账**（仍在库里，路径已迁出 `iterations/`）：

| 文件 | 原位置 | 新位置 | 为什么不能压缩 |
|---|---|---|---|
| `PROC-001-migration-ledger.md` | `docs/iterations/` | `docs/tasks/PROC-001-migration-ledger.md` | 是 claim/complete 的**运行时事实来源**：`scripts/resume.py`、`scripts/state_validate.py` 默认读它，任务领取与完成状态回放依赖它；压缩成散文会让 `--changes-only` 校验与冷启动重建失去依据 |
| `PROJECT_BOOTSTRAP-ledger.md` | `docs/iterations/` | `docs/tasks/PROJECT_BOOTSTRAP-ledger.md` | 是引导期审计账本，`.maestro/project-bootstrap.yaml` 与 `.maestro/local-worker.yaml` 的 `evidence_ref` 直接指向它（含 `#runtime-probe` 锚点） |

## 若确实要连基线一起重来

那是一次"治理基线重置"，不是文档整理：需要同时改 `contracts/traceability.csv`、`docs/tasks`、`docs/03`、`docs/15` 与三处守卫期望值，并重算覆盖率。该操作应单独出方案评审后执行。
