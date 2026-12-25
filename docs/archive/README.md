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
| `docs/spikes/**`、`docs/iterations/**` | `scripts/docs_lifecycle.py` 明示的不可删留存清单（证据与迭代记录） | 已按该脚本的清理白名单执行过，无剩余可清载荷 |

## 若确实要连基线一起重来

那是一次"治理基线重置"，不是文档整理：需要同时改 `contracts/traceability.csv`、`docs/tasks`、`docs/03`、`docs/15` 与三处守卫期望值，并重算覆盖率。该操作应单独出方案评审后执行。
