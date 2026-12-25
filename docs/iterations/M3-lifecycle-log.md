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

## 2026-12-26T02:20Z · 第 3 轮评审修复（末轮：零假设通读 + P2 收口 + 不回退确认）

- 触发：第 3 轮（末轮）「独立审核 + 修复」；本轮不假设前两轮结论正确，对 `53` §5/§6 与 `04`/`09` 的对象名、字段名、计数交叉带整体重读
- 零假设通读结论（DDL 侧全部实测，不引用前轮结论）：`53` §5 抽出的 DDL 对象仍是 **6 表 / 8 索引（3 个部分唯一）/ 9 触发器**（本轮把采纳血缘守卫补成 2 个，触发器 7→9）；`knowledge.approved` 在 `contracts/events.yaml:199` 确认既有，`knowledge.reviewVersion`、`contextPack.build` 在 `contracts/commands.yaml` 各 1 条，其余 10 个新命令 / 6 个新事件确为新增；`context_pack_items.omission_reason` 是自由 TEXT（KNO-05 的 `stale` 可行）
- 交叉带不一致（本轮新发现并修）：
  - `04` §15 的 `escalated_to` 与 DDL 列名 `escalated_to_employee_id` 不一致 → 统一到 DDL；并把「连续两轮无结论必须 escalated」的实现点由「`peer_sessions` 的 CHECK」改正为 **Domain Validator**（CHECK 只保证 escalated ⇒ 升级对象非空、closed ⇒ 结论字段非空）
  - `53` §7 的转录"`seq` 不可跳写"同样改为 Domain Validator（部分唯一索引只能挡重号，SQLite 表达不了"前一号必须存在"），`04` 同步
  - 内置执行器标识三方不一致：`04` 的 `adapter_id='builtin-host'`、CLI 目录的 `kind='maestro.builtin'`、demo `EXECS` 的 `id:'builtin'` → 在 `53` §3.1 写明"文档写 `adapter_id`、演示只写键"的口径，三者不再混成一个字段
  - 52 SES-01/SES-02 要求展示"是否封存 / 已压缩为摘要"，但 `employee_sessions` 没有 sealed 列 → `53` §9 明确**封存态不落列**，以 `artifacts` 里 `transcript_summary` 产物存在性 + `last_active_at` 推算，`session.transcript_sealed` 只是通知
- 6 条遗留 P2 全部收口：
  - demo 换流程（`ldRevise` 的"换成…驱动"）不再把已设执行策略重置为 `auto`、不再清空单节点工具覆盖（只清除新流程里已不存在的节点覆盖，并在提示里报数）；手工改过的标题与目录也保留
  - demo 跨流程"跳过节点"不再依赖固定节点名：按句子里宾语匹配节点名/岗位名，命中不了就说明"当前流程里没有含 X 的节点"，不再落笼统"没接住"
  - demo 新建同行会话不再写死 `N-FE` / `RUN-042`：绑定当前执行实例（`activeRun`）与其中正在执行的节点，弹窗显示绑定对象，落库带 `maxTurns`
  - `knowledge_entries.derived_from_template_version_id` 补状态守卫：`trg_knowledge_entry_derived_insert` / `trg_knowledge_entry_derived_update`（只能指向 `approved` 模板版本；模板事后 `deprecated` 不改写既有指针）
  - 52 §4 非功能需求补 `ITER2-NFR-01..08` 并逐条进 `contracts/traceability.csv`、挂到 TC-140/141/142/143/035/051（`case-cluster.schema.json` 正则相应接受 `ITER<n>-NFR-<两位序号>`）
  - `docs/15` 把原本堆在一个「V1.9.2」段里的 TC-105–TC-139 按实际批次切成四段（105–109 / 110–128 / 129–131 / 132–139），文档版本 1.5.0→1.6.0，编号与通过标准未改
- 另修：`52` UX-07 要求开工成功条显示「会话数预估 + 知识候选预估」，第 2 轮改成"带入 N 条已审知识"后已不满足该条 → 成功条改为「会话预估 X 段 · 已审知识带入 4 条 · 知识候选预估 X 条（每段会话至多 1 条）」；`53` §11「迁移可重复执行」与 DoD 口径对齐为"runner ledger 下不重入"
- 不回退确认（不做回退式返工）：追溯闭环保持 132/132 覆盖、0 未覆盖（第 2 轮 124/124 + 本轮 8 条 NFR）；契约 156/62/262、tasks 132、cards 132、pages 30 全部未变
- 守卫复验（第 3 轮修复后）：
  - PASS case_lint --strict: 0 error / 9 warning（用例簇 73 / 场景 328 / 需求 132/132 / 未覆盖 0）
  - PASS test_document_contracts: commands=156 events=62 schema_defs=262 tasks=132 cards=132 requirements=132 tests=142 pages=30
  - PASS test_schema_invariants: 全量不变量 PASS，`foreign_key_check []`
  - PASS test_doc_encoding: 852 files
  - PASS test_case_library: case library guards green
  - PASS 迁移 0007 dry-run: 基线 `contracts/schema.sql` + §5.1/§5.2 → 表 59→65、索引 42→50、触发器 76→85、`schema_version` 1.7.0、`foreign_key_check` 无输出
  - PASS 采纳血缘守卫实测 7 例：插 `candidate` 版本被拒、插 `approved` 通过、指针改指 `candidate` 被拒、改指不存在被拒、改指 NULL 通过、无关列更新通过、指针回填 `approved` 通过
  - PASS demo 自检: shot.py STATUS OK / scriptSyntax PASS / markupIntegrity PASS / consoleErrors 0 / brokenImages 0；jsdom 探针 13 页导航 deadNav=[] 、7 步路线逐 step 落地（launch×4 / live / sessions / executors）、开工（RUN-043，runs 3）→ 撤回（launched 清空、runs 2）→ 修订（验收 3→4、policy 保持 codex）→ 撤销（回到 3）
  - PASS 第 3 轮新增 3 条 demo 语义探针：换流程后 `policy` 仍为 codex 且提示「执行策略保持…/N 个覆盖随旧节点失效已清除」；跨流程「这次不要归档」返回「当前流程『问题驱动』里没有含『归档』的节点…」而非兜底；新建同行会话绑定 RUN-042/T-003，切换 `activeRun='RUN-041'` 后新会话绑 RUN-041/T-041
- 发布对账（2026-12-26 重发）：`maestro_v5_demo` = `app_17mpndhh9jr` 新 release `7723276607112301842` → `finished`；`+export` 取回 `index.html` SHA-256 `8d4e72962cd6…` 与本地 `docs/prototype/maestro_v5_demo.html` **逐字节一致**。`maestro_v4_integrated` = `app_17mpmca41m3` 线上产物仍为归档件（`80094d244468…` 与 `docs/archive/2026-12-25/maestro_v4_integrated.html` 一致）
