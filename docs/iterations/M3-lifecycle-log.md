# docs/ lifecycle operation log

## 2026-12-22T14:55:15.445714+00:00 · docs/ lifecycle cleanup (Option A)

- 触发：项目负责人确认选项 A（保留全部操作记录、任务卡与用例库）
- 机制：`scripts/docs_lifecycle.py`（三态 ACTIVE/COMPLETED/ARCHIVED + 白名单清理）
- 清理范围：spikes 非 evidence/adr 运行产物 + iterations 历史二进制（清单哈希 `e3b0c44298fc1c14`）
- 删除文件数：0；释放：0 bytes (0.00 MB)
- 索引同步：`docs/SHA256SUMS.txt` 移除 0 行；`docs/FILE_INDEX.txt` 移除 0 行
- 保留清单：spikes evidence/adr、tasks.yaml 与全部任务卡、iterations/*-session.md 与全部文本结论、cases/、contracts/、CHANGELOG.md、evidence/
- 可复核清单：`docs/iterations/M3-lifecycle-plan.txt`
- 守卫复验：见文末同次记录或当次终端输出
- 守卫明细：
  - PASS case_lint --strict: PASS: 0 error(s), 4 warning(s)
  - PASS test_i0_1_evidence: PASS I0.1 evidence gate (D-10/D-14): eight dependency packages PASS/UNSUPPORTED, TASK-I0.1-008 PASS with all client scenarios PASS, ADR sign-off present
  - FAIL test_document_contracts:  - broken local link: docs/iterations/i1.1/TASK-I1.1-001/evidence/runs/VERIF-I1.1-001-01/README.md -> screens/04-platform-limitations.png
  - PASS test_case_library: PASS: case library guards green
  - PASS sha256sum -c SHA256SUMS.txt: iterations/M3-lifecycle-log.md: OK

## 2026-12-22T14:56:39.234367+00:00 · docs/ lifecycle cleanup (Option A)

- 触发：项目负责人确认选项 A（保留全部操作记录、任务卡与用例库）
- 机制：`scripts/docs_lifecycle.py`（三态 ACTIVE/COMPLETED/ARCHIVED + 白名单清理）
- 清理范围：spikes 非 evidence/adr 运行产物 + iterations 历史二进制（清单哈希 `aac5df017b293187`）
- 删除文件数：11761（原清单 11765，其中 4 张被 PCR/README 本地链接引用的证据截图已保留）；释放：1467584780 bytes (1467.58 MB)
- 索引同步：`docs/SHA256SUMS.txt` 移除 0 行；`docs/FILE_INDEX.txt` 移除 47 行
- 保留清单：spikes evidence/adr、tasks.yaml 与全部任务卡、iterations/*-session.md 与全部文本结论、cases/、contracts/、CHANGELOG.md、evidence/
- 可复核清单：`docs/iterations/M3-lifecycle-plan.txt`
- 守卫复验：见文末同次记录或当次终端输出
- 守卫明细：
  - PASS case_lint --strict: PASS: 0 error(s), 4 warning(s)
  - PASS test_i0_1_evidence: PASS I0.1 evidence gate (D-10/D-14): eight dependency packages PASS/UNSUPPORTED, TASK-I0.1-008 PASS with all client scenarios PASS, ADR sign-off present
  - PASS test_document_contracts: PASS: document contracts, traceability, task graph, page map, local links and prototype syntax
  - PASS test_case_library: PASS: case library guards green
  - PASS sha256sum -c SHA256SUMS.txt: iterations/M3-lifecycle-log.md: OK

## 2026-12-25T15:37:29+00:00 · docs/cases 归档 + V2.0 三件交付物重生成

- 触发：V2.0 迭代（两式开工 / 内置执行器 / 会话转录 / 知识沉淀）需要一份干净的、互不矛盾的文档基线
- 归档范围：`docs/50_需求到开工的两式交互方案.md`（UX-002 v0.1.6）、`docs/51_会话记录与知识沉淀设计.md`（SES-001 v0.1.0）、`docs/prototype/maestro_v3_2_prototype.html`、`maestro_v3_3_supplemental_pages.html`、`maestro_ux002_launch.html`、`maestro_v4_integrated.html` → `docs/archive/2026-12-25/`（`git mv` 保留历史，内容零改动）
- 新增：`docs/52_迭代需求_V2.0.md`（25 条 ITER2-FR）、`docs/53_技术方案_V2.0.md`（迁移 0007 提案 + 契约增量提案）、`docs/prototype/maestro_v5_demo.html`（13 页可点，7 步演示路线）
- 索引同步：`docs/FILE_INDEX.txt` 与 `docs/SHA256SUMS.txt` 随文档增删重算；`docs/prototype/README.md`、`docs/archive/README.md` 记录归档去向
- 引用修复：`docs/03`、`docs/00` 指向旧原型的路径改为归档路径 + 现行演示；`cases/` 58 个用例的 `prototype_ref` 由 `docs/prototype/maestro_v3_2*`/`v3_3*` 改为 `docs/archive/2026-12-25/…`；`scripts/case_lint.py` 增加 `prototype_ref` 目标存在性校验（此前无人校验，归档即静默断链）
- 第 1 轮评审修复（P0/P1）：`session_turns` 的复合 UNIQUE 因二选一 FK 恒有 NULL 而完全失效 → 改为 host/peer 两个部分唯一索引；开工会话转录补 `work_item_id`/`sensitivity`；迁移规模由「5 表 3 索引、59→64」更正为「6 表 8 索引、59→65 表、42→50 索引」；`knowledge.approved` 事件与既有契约重名 → 改为复用；重派终态由 `interrupted` 改为 `cancelled`（`interrupted` 仍在 live 集合，会撞 `idx_assignment_one_live_per_node_task`）；P05/P02 页面编号误标更正
- 守卫复验：见文末同次记录

- 守卫明细（第 1 轮修复后复验）：
  - PASS case_lint --strict: PASS: 0 error(s), 9 warning(s)
  - PASS test_document_contracts: commands=156 events=62 schema_defs=262 tasks=132 cards=132 requirements=99 tests=138 pages=30
  - PASS test_doc_encoding: UTF-8 strict decode 848 files
  - PASS test_case_library: case library guards green
  - PASS sha256sum -c SHA256SUMS.txt: 814 行全 OK，0 失败
  - PASS 迁移 0007 提案 dry-run: 基线 schema.sql 加载后顺序执行 §5.1/§5.2 DDL，exit=0，表 59→65、索引 42→50、schema_version 1.7.0、foreign_key_check 无输出
  - PASS 演示页自检: shot.py STATUS OK / scriptSyntax PASS / markupIntegrity PASS / consoleErrors 0 / brokenImages 0；13 页 106 次点击 errors=[] deadNav=[]

## 2026-12-25T16:05Z · 第 2 轮评审修复（独立复核 + 追溯闭环 + 发布对账）

- 触发：第 2 轮「独立审核 + 修复」；本轮不假设第 1 轮结论正确，对 52/53/demo 重新实测
- 追溯闭环（第 1 轮遗留 P0-5 收口）：`cases/schema/case-cluster.schema.json` 的 `requirement_ids` 正则放宽为同时接受 `ITER<n>-FR-<域>-<两位序号>`（此前两位序号根本进不了 schema，是"补了 CSV 也补不成"的根因）；新增 `cases/planning/TC-140.yaml`（UX 8 条）、`cases/dispatch/TC-141.yaml`（EXE 5 条）、`cases/crosscut/TC-142.yaml`（SES 6 条）、`cases/crosscut/TC-143.yaml`（KNO 6 条），共 18 个场景；`contracts/traceability.csv` 追加 25 行（保持 BOM + CRLF，diff 恰为 +25 行）；`docs/15` 新增「V2.0 迭代验收用例（TC-140–TC-143）」段并更正头部悬空的 `TC-001..TC-131` → `TC-001..TC-143`；`cases/INDEX.md`、`cases/coverage.json` 由 `--write` 重算（簇 69→73、场景 310→328、需求覆盖 99/99→124/124）
- 52/§7·§9 由"待补"改为"已登记（2026-12-25 完成）"并写明原子提交的必要性；03 §18 的「V3.2 原型覆盖 P00–P16 / 两个原型均为静态数据」陈旧引用改为原型沿革 + 现行演示
- 53 新增（第 2 轮复核带出的 P1）：模板层 5 个守卫触发器（approved 不可改、`current_version_id` 只指本模板 approved、当前版本不可降级、历史不可删）；`knowledge_invalidations` 补 `trg_knowledge_invalidation_no_rewrite` / `_no_delete`（此前表只"标称 append-only"，实测 UPDATE/DELETE 均放行）；前向 FK 顺序陷阱写明「模板 NULL → 版本 → 回填指针」；§6 同步清单补 `src-tauri/desktop/src/db.rs` 的 `PUBLISHED_MIGRATION_FILES`（漏登记 0007 = 发布产物里没有迁移文件）与 `tests/test_schema_invariants.py`（第二个计数/版本守卫）；写命令标 mutating + `idempotency_key`；DoD 由"迁移可重复执行"改为 ledger 口径
- 04 §7 内置执行器（内置 Adapter、Preflight 项、不写入 Employee/Team/Workflow 快照）+ §15 V2.0 增量对象；09 末节改为 V1.6.0 Snapshot（59 表 / 42 索引）+ 1.7.0 增量（59→65 表 / 42→50 索引 / 触发器 76→83）
- demo（P1）：`nav()` 统一 `closeModal()`，修掉「演示路线第 3 步映射抽屉遮挡第 4–7 步」；`ldRevise` 空元素守卫；侧边栏执行器徽标首帧不再显示 5（健康数 4）；开工成功条的"3 条知识候选"硬编码改为按已审知识实测
- 发布对账：V2.0 演示线上应用确认为 `app_17mpndhh9jr`（`maestro_v5_demo`），V4 内容误发布的 `app_17mpmca41m3` 已用归档件还原；两个应用最近 release 均 `finished`，`+export` 取回的 `index.html` 与本地文件 SHA-256 逐字节一致（v5 = `04872cb5…`，v4 = `80094d24…`）
- 守卫复验（第 2 轮修复后）：
  - PASS case_lint --strict: 0 error / 9 warning
  - PASS test_document_contracts: commands=156 events=62 schema_defs=262 tasks=132 cards=132 requirements=124 tests=142 pages=30
  - PASS test_doc_encoding: 852 files
  - PASS test_case_library: case library guards green
  - PASS sha256sum -c SHA256SUMS.txt: 812 行全 OK / 0 失败（同时清掉 09、10 两条历史重复行）
  - PASS 迁移 0007 dry-run: 59→65 表 / 42→50 索引 / 触发器 76→83，`foreign_key_check` 无输出
  - PASS 守卫触发器实测：模板层 5 条 + 失效判定 2 条逐项拒绝非法写、放行合法序列
  - PASS demo: shot.py STATUS OK / consoleErrors 0；jsdom 探针「路线 1–7 步、开工→撤回 3→3→2 无残留、修订→撤销可逆、`ldRevise` 不抛异常」
