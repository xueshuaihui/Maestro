# Changelog

## Unreleased — 2026-12-26 历史沉积压缩：删除 docs/spikes + docs/iterations，发布压缩总结

- **治理变更**：`docs/spikes/**` 与 `docs/iterations/**` 移出工作树（**2,169 文件 / 199,132 KB**，`docs/` 由 2,405 文件 / 202,736 KB 降到 238 文件 / 3,472 KB），证据留存策略由「库内长期留存」改为「库内压缩总结 + git 历史可追溯」，删除依据为项目负责人直接指令（历史流水被判定为检索噪声）。原始文件全部可用 `git show f932132b:<path>` 取回。
- **新增 `docs/54_版本历史压缩总结_V1.1-V2.0.md`**：§1 版本时间线（I0.1 → I1.1 → REPLAN → M0–M3 → V2.0，含迁移链 0001–0006 与 PROC-001 账本要点）、§2 I0.1 九个 spike 的结论与被否方案、§3 I1.1 十七个任务逐条结论（001–017，含 008 零产出与 012 待复验）、§4 ADR-0001~0020 汇总与「取消内置执行器没有 ADR」这一事实、§5 教训与返工、§6 删除记录、四份单独搬出的活资产与取回命令。
- **单独保留（未压缩）**：`docs/tasks/PROC-001-migration-ledger.md`、`docs/tasks/PROJECT_BOOTSTRAP-ledger.md`（运行脚本与 `.maestro` 的 `evidence_ref` 直接依赖）、`docs/tasks/ci/ci-plan.json`、`docs/tasks/ci/cargo-lock.sha256`（`ci.yml` 的活镜像），后者四个文件同步改了引用它们的脚本与测试。
- **守卫改法（存在则校验、缺失则跳过并计数）**：`tests/test_i0_1_evidence.py`（打印 9 个证据包已归档）、`tests/test_client_validation_contracts.py`、`tests/test_git_collaboration_contract.py`、`tests/test_dor_precheck.py`（PCR 语料缺失时 skip）、`scripts/dor_precheck.py`（stderr 明确 ARCHIVED，避免 0/0 假绿）、`scripts/run_ci_plan.py`（`--plan` + 取回提示）、`scripts/docs_lifecycle.py`（不再 `mkdir` 复活已删目录）；`docs/quick-start.md` 的断链改指 `docs/54`。
- **索引重建**：`docs/FILE_INDEX.txt`（`File count: 236`）与 `docs/SHA256SUMS.txt`（236 行）按磁盘实际内容重算。
- **闸门**：`case_lint --strict` 0 error / 9 warning（簇 73 / 场景 330 / 需求 132/132）、`test_document_contracts`（156/62/262/132/132/132/142/30，本地链接全通）、`test_doc_encoding` 768 文件、`test_case_library`、`test_schema_invariants`、`test_i0_1_evidence`、`shasum -c` 236 行全 OK、`docs_lifecycle.py --verify` 5/5 PASS；demo 自检 13 页 / 7 步 / `errorCount: 0`。

## Unreleased — 2026-12-25 业务界面清理内部任务编号（看板 `rSiEkJ`）

- **文案清理**：移除业务界面中暴露的开发计划编号（`P06` / `P07` / `P11` / `P12`、`S4-I`），工作流库四个页签改为「工作流库 / 节点与岗位 / 门禁与接管工作台 / 流程画布」，卡片标题、页面描述、空态提示、绑定按钮与画布图例同步改为纯业务语言；保留内置流程节点编号 `S1..S9`（业务数据）、代码内部 tab key 与注释。未改后端、契约与迁移（1.12.0 / 156 / 62 / 262，schema 1.6.0）。
- **守卫**：前端 typecheck / lint / test（node 118/118 + 组件 86/86）/ build、Rust `cargo test --lib`（159 passed）、release 构建通过；安装版同步为 SHA256 `2882deff…`，UIA「无内部编号」断言与打包产物静态检查 0 命中，内容级真机断言待补（自动化脚本被安全策略拦截），见 `evidence/ui-label-cleanup/` 与 `docs/iterations/M3-session.md` §13.12。

## Unreleased — 2026-12-24 工作流可视化交互画布 P12（看板 `rMPIs8`）

- **新增 P12 流程交互画布**：引入 `@xyflow/react@13.1.0`（MIT，许可证白名单通过），以真实 `nodes`/`edges` 自动分层绘制 DAG，支持缩放、平移、拖拽、适应视图、小地图、门禁选项标签、岗位就绪/blocked 状态与节点点选联动；内置模板显示中性「内置模板」状态。P06 内置行新增「流程画布」快捷入口，P07 新增「在流程画布查看当前草稿」，P12 草稿节点可一键跳回 P07 绑定岗位。契约与迁移不变（1.12.0 / 156 / 62 / 262，schema 1.6.0）。
- **真机验收 PASS**：release 客户端 `maestro-desktop.exe`（sha256 `cac67a6b…`）UIA + 截图 18/18 检查通过，覆盖 A 并行分叉汇合、B 可裁剪/可选门禁、C I3 人工复核、D G1d/E1、草稿 `s4a-bind-draft` 画布与 P07 跳转、工具栏与侧栏回归；证据 `evidence/workflow-canvas/`。
- **守卫**：Python 12 项、前端 typecheck/lint/test（node 118/118 + 组件 86/86）/build、Rust fmt/clippy/test --lib（159 passed）/build --release 全绿；新增 `scripts` 无变化，详见 `docs/iterations/M3-session.md` §13.11。

## Unreleased — 2026-12-23 内置工作流 FINAL 整体验收（看板 `ryP6TS`）

- **整体验收 PASS**：`scripts/m4_builtin_workflows_demo.py` 驱动 release 客户端真实 daemon（隔离 runtime/库，真实 JSON-RPC）走通库→详情→采纳→绑定内置岗位→新建需求→门禁放行/拦截：4 条内置流程读取与资产逐项相等、10 内置岗位可解析、团队采纳单事务写四表/重复拒绝/移除只保留档案/重选/幂等重放、四流程各自采纳独立草稿并校验 `workflow.get` 节点/边/门禁全等、`workflow.setNodeRole`、`workItem.create`+`list` 回读、正向全门禁 pass/skipped + T18 退出码 0 + preflight 20/20、每流程反例必拦（A G1 R1→H1/H7、B G2c R1、C I1 R2→H14、D G1d terminate）、内置定义哈希全程不变；64/64 演示检查通过。
- **48 场景聚合**：`gate.json` `verdict=PASS`、48/48 场景 PASS、373/373 检查项；26 个继承 S3-A 场景级 gate、7 个由 S2-A report 分组、15 个由 M4/引擎/Rust/组件/S4-A 证据派生（每场景 `scenarios/<TC-ID>/gate.json`）。
- **用例转绿**：`cases/workflow/TC-132..139` 共 48 个场景 `status: red→green`，`cases/coverage.json` 重生成（red 262 / green 48）；`tests/test_builtin_workflow_engine.py` 更新真实用例簇断言。
- **守卫**：18 项全 rc=0（schema 1.12.0/156/62/262、document contracts、doc encoding 859 文件、task readiness、case library、workflow lint + self-test、engine 26/26、`case_lint --strict` 0 error/9 warning、UI 数据 --check、前端 typecheck/lint/test 118+79/build、cargo fmt/clippy/test --lib 159 passed）；`scripts/workflow_engine/demo_fixtures.py` 为提取的通用夹具模块；详见 `docs/iterations/M3-session.md` §13.10。

## Unreleased — 2026-12-23 内置工作流 S4-A 真机验收与 P06 九态补全（看板 `rx96na`）

- **真机验收通过（release 客户端 + UIA 精确名称驱动，证据 `evidence/builtin-workflows-s4a/`）**：P06 内置只读与采纳（`WORKFLOW_ADOPTED`，采纳结果节点 11/边 11/`definition_json` 与内置 A 全等）、重复采纳 Conflict 保留输入、用户列表与内置分离；P07 新建草稿并绑定 `plan→builtin:growth_marketing:v1`、`review→builtin:qa_engineer:v1` 均 `NODE_ROLE_SET` 且三段岗位模板只读展示，`builtin:ghost:v9` 夹具显示 `blocked` 指名缺失版本，UI 改绑 `builtin:product_manager:v1` 恢复就绪；P11 全章节只读渲染（chips 4/15/76/75/1/15(35)/17/7/8、R1/R2/R3、G6.C6、G1 口径、H1–H17、7 能力、8 度量）。
- **验收修复**：用户工作流列表过滤内置定义（不再混入 4 条内置并可点校验/发布）；P06 补齐 `isConflictError`/`WorkflowConflictAlert`（`workflow-conflict`）、`WorkflowRefreshingNotice`（`workflow-refreshing`）、空态重载（`重新加载工作流`/`重新加载内置流程`）、`workflow-detail-partial`（`重试加载节点摘要`）、`builtin-refreshing`、离线 3s 轮询重连并重取选中详情及「↻ 刷新工作流库」按钮；新增组件测试覆盖九态（`TC-112.S03`）。
- **断连验证（TC-139.S04）**：仅杀 daemon 后显示「Daemon 未连接：写操作已禁用」+ 缓存可能过期提示 + `DAEMON_UNAVAILABLE`；写按钮禁用，已填 `s4a offline adopt` 保留且禁用；断连与重连尝试期间 `definitions/versions/events` 保持 `11/11/396`（`asset.version.published` 仍 8 条，无重复采纳/发布）。边界：客户端 transport 缓存首启 daemon 端点，页面轮询/重连按钮无法挂接新 daemon（`heartbeat_stale`/`shutdown_completed`），需重启客户端恢复；组件测试覆盖 mock 重连重取。
- **测试**：`pnpm test`（node 118/118 + 组件 79/79）、`pnpm lint` 0、`pnpm typecheck`、`pnpm build` 通过；契约/迁移未改（1.12.0 / 156 / 62 / 262）。详见 `docs/iterations/M3-session.md` §13.9。

## Unreleased — 2026-12-23 内置工作流 S4-I 工作流库 / 门禁工作台 UI（看板 `r24kwy`）

- **后端只读投影（契约仍为 1.12.0 / 156 / 62 / 262，未加命令/事件/`$defs`）**：`workflow.get` 在既有 `Asset` 上补充 `builtin_key`、`gates`、`gate_options`、`nodes`、`edges`，每个节点计算 `role_state`（`ready` / `blocked`）与 `role_block_reason`（岗位版本缺失、未发布或归档时指明具体版本）；新增 Rust 测试覆盖内置 A 节点就绪 → 岗位归档后 `blocked` → 改绑后恢复。
- **前端 IPC 契约**：`ipc.ts` 新增 `BuiltinWorkflowView`/`BuiltinWorkflowList`/`BuiltinWorkflowAdoptResult` 严格解析与 `listBuiltinWorkflows`/`adoptBuiltinWorkflow` 方法；`asAsset` 解析新附加字段（`gate_options`/`node_config` 拒绝数组、`version_no` 正整数）；`ipc.test.ts` 增 5 组契约测试。
- **只读目录生成与漂移守卫**：新增 `scripts/gen_builtin_workflow_ui_data.py`（`--check`）生成 `src/src/features/workflows/builtin-workflow-data.ts`（4 流程 / 15 门禁 / 76 检查项 / 35 否决项 / 17 升级单 / 7 能力 / 8 度量 / 5 规则）；组件测试逐字段比对生成物与 `data/builtin-workflows/v1.0.0.json`。
- **P06 / P07 / P11 页面**：`WorkflowLibraryPage` 改三页签——P06 内置流程只读徽标与只读详情、填名采纳、用户工作流校验/发布/详情/新建、无权限隐藏正文并提供申请入口（TC-136.S05）；P07 草稿节点岗位绑定、`blocked` 原因与改绑恢复、内置岗位三段只读模板（TC-137.S01~S06）；P11 门禁逐项判定口径/证据路径/人签 `G6.C6`/H1–H17 升级单/7 能力/8 度量。Daemon 断连保留缓存并禁用写操作（TC-139.S04）。
- **测试**：`pnpm test` 118 + 78 通过（新增 13 组）、`pnpm lint`/`typecheck` 通过、`cargo test --lib` 159/159；详见 `docs/iterations/M3-session.md` §13.8。

## Unreleased — 2026-12-23 内置工作流 S3-A（看板 `riWAej`）

- **S3-A 验收通过（独立验收 26/26 场景、237/237 断言）**：新增 `evidence/builtin-workflows-s3a/verify_workflow_acceptance.py`，不复用 `samples.py` 与 S3-I 单测夹具，从零构造 A/B/C/D 事项目录逐场景验证 TC-132.S01~S09、TC-133.S01~S06、TC-134.S01~S06、TC-135.S01~S05：正向流程全链路放行，反例逐项命中 R1 返工 / R2 升级 / 一票否决 terminate / `conditional` 缺签 / H1–H16 升级与 H2/H5/H11 停手；证据 `report.json`、`gate.json`、`acceptance.log`、`scenarios/<TC-ID>/gate.json` 26 份、`preflight/` 8 份、`gates/` 7 份本地留档（`evidence/` 按 `.gitignore` 不入库）。
- **验收暴露并加固 3 处引擎边界**：① 仅资产声明 `gate_options[gate].optional/croppable` 的门禁（B 流程 G3/G5）可跳过，A/C/D 即使置 `skipped=true` 或走绿色通道也照常判定（`asset.gate_skippable`，`evaluate_gate`/`downstream_allowed`/`preflight_checks` 共用），堵住绕开 G5.C2/G5.C5 的旁路；② C 流程 `C/incident.yaml#incident_at` 晚于 `log.jsonl` 任一已记录事件 1 分钟以上即判篡改（`engine._incident_at_tampered`），I3 时把 I3.C1 改判 fail（`reason=incident_at_tampered`）并在结果与 `gates/I3.yaml` 落 `incident_at_tampered: true`，防止改晚 `incident_at` 洗白 RCA 逾期；③ `capabilities.apply_level(..., persist=True)` 在超限/拒绝（`blocked/refused`）时写 `item.status=escalated`，`downstream_allowed` 首查 `escalated` 即返回 `code=ESCALATED` 拒绝下游动作。
- **测试**：`tests/test_builtin_workflow_engine.py` 同步更新 TC-132.S05/S09、TC-134.S03 断言，26/26 passed；守卫 `test_schema_invariants`（1.12.0 / 156 / 62 / 262）、`test_document_contracts`、`test_doc_encoding`（838 文件）、`builtin_workflow_lint`（`manifest_diff=0`）、`case_lint --strict`（0 error / 9 既有 warning）、`docs/SHA256SUMS.txt`（808 条 0 失配）全 rc=0。详见 `docs/iterations/M3-session.md` §13.7。

## Unreleased — 2026-12-23 迁移后置检查改为基线对比

- **问题**：`0005_v1_4_to_v1_5.sql` 是纯 additive，但迁移后的 `PRAGMA foreign_key_check` 用绝对值判定，只要有一条**迁移前就存在**的悬挂引用就 `DB_MIGRATION_POSTCHECK_FAILED` → 恢复快照 → 版本退回 1.4.0。真实安装（`cli_installations.last_scan_id='d7-fixture'` 指向不存在的 `cli_scan_runs` 行，2026-12-17 M0-D7 证据夹具直接写库留下）因此永久无法升级，界面表现为启动扫描四张卡全「—」，根因是 `migrateDb()` 失败被汇总成 `SCAN_FAILED`。
- **改动**：`migrations.rs` 在 `apply_pending` 之前取一次基线，`post_check` 只对**本次新增**的悬挂引用 fail-closed；旧违规原样保留并写入 `MigrationReport.tolerated_foreign_key_violations`（不进 IPC 契约）。比较先按完整四元组精确匹配（可精确指认新行），再按 `(table,parent,fkid)` 计数匹配（0002 重建表导致 rowid 变化，避免把历史违规误判为新）；新增 `ForeignKeyViolation` 类型与 `Db::foreign_key_violation_detail()`，`foreign_key_violations()` 语义不变。
- **可审计**：成功容忍时运维日志多一行 `command=db.migrate outcome=ok event=foreign_key_violations_tolerated count=… detail=…`，`db.migrate` 的 IPC 返回不变。
- **测试**：`maestro-infrastructure` 78 通过（新增既有违规容忍、迁移新增违规仍失败两条）；desktop lib 146 通过（新增 1.4.0 脏库升级到 1.5.0 的命令级用例）。
- **真机验证**：真实安装升级 `1.4.0 → 1.5.0`（`state=MIGRATED applied=1 waived=1`），旧悬挂引用保留，启动扫描出真实数字（发现 172 / 可用 1 / 异常 2 / 未分类 65→85），`DB_MIGRATION_POSTCHECK_FAILED` 横幅消失；运行时包 `rt-e2e-2` 仍生效。
- **文档**：`docs/09_持久化数据模型.md` §5 明确基线对比语义与理由。

## Unreleased — 2026-12-23 内置工作流 S3-I（看板 `rYbPYP`）

- **门禁判定引擎（纯脚本、契约不变 1.12.0 / 156 / 62 / 262）**：新增 `scripts/workflow_engine/`（`asset/expr/documents/context/engine/capabilities/metrics/preflight_checks/case_baseline/samples`）与入口 `scripts/preflight.py`、`scripts/check_evidence_t18.py`：解析全部 76 条检查表达式与 35 条门禁否决触发器（受限表达式语法，无 `eval`），按事项目录只读取证并执行 T18 三字段校验（`ts/version/producer`，缺/不可读即该检查项 fail）；四态判定 `pass/conditional/reject/terminate`，一票否决优先于 R1/R2/R3 与人签；`conditional` 不伪造签名并附 24h 补件清单；R1 两次返工额度用尽开 H1、同一检查项连续 3 次失败开 H7 并挂 blocked（篡改 `gates/*.yaml` attempt 被拒绝）；R2 按检查项映射开 H15/H16/H9/H14/H8/H1，R3 写 `S7/gray.yaml.auto_rollbacks` 且失败开 H10；H1–H17 升级单逐字使用资产表中的 target/deadline_hours/timeout_default 与四节正文。
- **能力与等级**：`process/capabilities.yaml` 7 项能力降级与证据链接，`item.level=min(风险上限, 能力上限)`；能力缺失走人工核对记录分支（G5.C4/G5.C6/G7.C3）或 G7.C2 一律 fail；请求等级超上限开 H11 且只写上限、不自我提权，不可逆动作/对外通知开 H2/H5。
- **预检与度量**：`scripts/preflight.py` 实现 SC-01~SC-20（SC-13 人工确认、SC-14 脚本+cross_check、其余脚本），20 项违例注入均非零退出并输出 SC 编号；`metrics.compute_metrics` 只读计算 M-01~M-08；`case_baseline` 对 B 流程 red 场景阻断领取。
- **测试**：`tests/test_builtin_workflow_engine.py` 26 组全过（TC-138.S01~S06、TC-132.S02~S07/S09、TC-133.S02~S05、TC-134.S02~S05、TC-135.S02~S05，含正向 A 流程 8 门禁全 pass + 预检 20/20）。详见 `docs/iterations/M3-session.md` §13.6 与 `docs/10_IPC_API与事件契约.md` S3-I 段。

## Unreleased — 2026-12-23 内置工作流 S2-A（看板 `rY6OrA`）

- **S2-A 真机后端验收（通过，96/96）**：新增独立验收脚本 `evidence/builtin-workflows-s2a/verify_backend_acceptance.py`，在隔离 runtime/db 上启动真实 `maestro-desktop.exe --daemon`（debug，契约 1.12.0 / schema 1.6.0），经真机 TCP IPC 覆盖 TC-136.S01~S04 与 TC-139.S01~S03：只读拒绝不占幂等键、四流程独立采纳与 WF-001/WF-002 共存、编辑发布新版本、幂等重放与冲突、删除内置定义后 seed 恢复、并发同名采纳、并发同键不同请求体、并发同 `expected_version` 更新与并发发布、重启持久化；证据 `evidence/builtin-workflows-s2a/`（`report.json` / `gate.json` / README）。两次独立运行均 96/96 PASS。
- **验收发现并修复 2 处并发缺口**：① 并发两次同名采纳此前会各建一条同名草稿（无名称唯一校验、无写串行化）；② 同幂等键不同请求体并发采纳此前会双双成功并互相覆盖幂等行。现于 `assets.rs` 引入进程级 `WORKFLOW_WRITE_LOCK`，串行化 `builtinWorkflow.adopt` / `workflow.updateDraft` / `workflow.publish` / `workflow.deprecate`（守护进程单实例持库，串行化使乐观前置校验与写入原子）；`builtinWorkflow.adopt` 与 `workflow.updateDraft` 改名在保存时校验工作流名称跨全部定义唯一（冲突在 `begin_persistent` 前以 `IPC_INVALID_ARGUMENT: a workflow with this name already exists` 拒绝且不占幂等键；重放自身仍返回存储结果）。并发同名仅一条成功、同键不同体一条成功一条 `IDEMPOTENCY_CONFLICT`、同 `expected_version` 更新一条成功一条 `VERSION_CONFLICT`、同一草稿并发发布仅一条 `asset.version.published`。
- **测试**：`builtin_workflows.rs` 新增 5 项（重复名拒绝不占键与改名冲突、并发同名唯一胜者、并发同键不同体冲突、并发同版本 `VERSION_CONFLICT`、并发发布单事件）；desktop lib **141 passed**（136 + 5）。契约不变（1.12.0 / 156 命令 / 62 事件 / 262 `$defs`），迁移不变（0006 / schema 1.6.0）。详见 `docs/iterations/M3-session.md` §13.5。

## Unreleased — 2026-12-23 内置工作流 S2-I（看板 `rysI5g`）

- **契约 1.12.0（additive-only）**：新增 `builtinWorkflow.list` / `builtinWorkflow.adopt` 与 `BuiltinWorkflowView` / `BuiltinWorkflowList` / `BuiltinWorkflowAdoptRequest` / `BuiltinWorkflowAdoptResult`（156 命令 / 62 事件 / 262 `$defs`）；补齐并 expose `workflow.updateDraft` / `workflow.deprecate`（Tauri 78 命令，前端 allowlist 同步）。
- **迁移 0006（schema 1.6.0）**：`workflow_versions` 新增 `builtin_key` 与废弃元数据列及索引，`contracts/schema.sql` 同步；`db.migrate` 后在事务内幂等 seed 4 条内置工作流（4 定义 / 4 版本 / 28 节点 / 25 边，节点角色全部解析到内置岗位），重复 migrate 零重复，删除后可按 `builtin_key` 恢复新版本且不影响用户草稿。
- **只读边界与幂等**：内置工作流对 `workflow.publish` / `workflow.updateDraft` / `workflow.deprecate` 在 IPC 边界只读拒绝且不占幂等键；`builtinWorkflow.adopt` 生成独立草稿（`builtin_key = NULL`），同 key 同 body 重放返回存储结果、不同 body 返回 `IDEMPOTENCY_CONFLICT`；用户 `updateDraft` 校验 `expected_version`（过期 `VERSION_CONFLICT`），`deprecate` 落 `asset.version.deprecated` 事件。
- **测试**：`builtin_workflows.rs` 6 项 + `daemon.rs` dispatch 往返 1 项；desktop 136 项、infra 76 项、`test_schema_invariants`、`test_document_contracts`（156/62/262）、前端 65 项全通过。详见 `docs/iterations/M3-session.md` §13.4。

## Unreleased — 2026-12-23 内置工作流 S1-A（看板 `rtYwJ5`）

- **S1-A 验收通过**：对 S1-I 静态资产（提交 `64aa5e1`）做独立验收，31/31 项通过：JSON Schema 0 error、4 流程门禁序列与任务卡一致、15 门禁 76 检查项（A=44）计数逐项一致、检查项证据/失败动作/唯一 human 项 `G6.C6` conditional 合规、全部节点角色解析到 10 个内置岗位且无捏造角色、否决 `veto_ref`/`trigger_checks` 双向绑定无悬空、H1–H17 连续且 H15/H16 含「不得 done」、`doc_refs` 无悬空、manifest counts 一致、DAG 无环、清单计数 36/15/20/8/7/24/5 与 `SHA256SUMS` 806 条全匹配。
- **守卫复跑**：`builtin_workflow_lint` PASS（`manifest_diff=0`）、`--self-test` 11/11、`test_builtin_workflow_lint`、`case_lint --strict`（0 error / 7 既有 warning）、`test_document_contracts`（154/62/258）、`test_schema_invariants`、`test_doc_encoding`（797 文件）全 rc=0。证据 `evidence/builtin-workflows-s1a/README.md`，详见 `docs/iterations/M3-session.md` §13.3。
- **边界**：手册 v2.0 原文仍缺失，一致性基准为 `expected-manifest.yaml` 与 `TC-132~TC-139` 红线；原文到位后回补复核。

## Unreleased — 2026-12-23 内置工作流 S1-I（看板 `riQu44`）

- **内置工作流静态资产（S1-I）**：新增 `data/builtin-workflows/v1.0.0.json`（4 流程 / 15 门禁 / 76 检查项 / 15 道门禁一票否决共 35 条 / H1–H17 接管点 / 36 阶段卡 / 15 模板 / 20 自检 / 8 度量 / 7 能力基线 / 24 术语 / 5 规则），`expected-manifest.yaml` 预期清单与 `v1.0.0.schema.json`（JSON Schema 2020-12，闭合对象）。全部节点角色 `builtin:<job_key>:v1` 解析到 10 个内置岗位。
- **校验**：新增 `scripts/builtin_workflow_lint.py`（schema + 结构不变量 + 岗位解析 + 文档引用 + manifest 逐字段对比，`manifest_diff=0`；11 项负向注入自测全检出）与 `tests/test_builtin_workflow_lint.py`。`case_lint --strict` 0 error，`test_document_contracts`/`test_schema_invariants`/`test_doc_encoding` 全绿。契约/迁移/运行时零改动；证据 `evidence/builtin-workflows-s1/README.md`，详见 `docs/iterations/M3-session.md` §13.2。
- **边界**：手册 v2.0 原文未入库；资产按 `cases/workflow/TC-132~TC-139` 红线与 `docs/08`、`docs/25`、`docs/26`、`docs/15` 重构，预期清单为逐字段比对基准。
## Unreleased — 2026-12-23 动态更新（UPD-001，壳内更新器）

- **壳内更新器（新增 `src-tauri/desktop/src/update.rs`）**：按已签名的远端索引完成「检查 → 验签 → 下载 → 哈希 → 解包 → 逐文件校验 → 暂存 → 下次启动激活」，含 `last_known_good` 回滚、连续 2 次启动失败自动回滚并把该 `release_id` 记入本地黑名单、`seq` 水位防回放；错误码与发布侧 `scripts/update_pack/verify.py` 同源（`UPD_*`）。
- **自定义协议承载 UI**：`maestro://localhost/index.html`，活动运行时包的 `web/` 优先、内置资产兜底、缺省 404，统一 `Cache-Control: no-store`，因此换包只需重启。`tauri.conf.json` 的 `app.windows` 清空，窗口改在 `setup` 内按 `active` 指针创建。
- **同二进制 CLI 入口**：`--update-status/check/download/boot/apply/rollback` + `--data-dir`/`--update-index-url`（GUI 可用数据目录下的 `update.dev.json`）。本轮**不新增 IPC 命令**，`update.*` 契约增量留到 1.11.0 的下一批。
- **传输策略**：仅 `https://`，明文 `http://` 只对 loopback 主机放行（开发期本机源，签名仍是唯一安装闸门）。
- **依赖（D2，见 `docs/49_UPD-DEP-01_更新器依赖决策卡.md`）**：新增 4 个 registry 包（`ed25519-dalek`/`curve25519-dalek`/`tar`/`zstd`），`flate2`/`reqwest`/`semver`/`base64` 本就在 desktop lock 内；根 workspace 仍为零第三方 crate。
- **打包脚本修正**：`db_schema` 默认值改从 `migrations/` 推导（与壳 `build.rs` 同规则）——原先读 `docs/MANIFEST.md` 会产出被壳以 `UPD_DB_SCHEMA` 拒绝的包。
- **本机验证**：真实安装的未签名 `.app` 上走通「本机源发一版 → 暂存 → 重启 → 新 UI 生效」；篡改包被 `UPD_HASH_MISMATCH` 拒绝且不改动现有版本；模拟连续失败启动触发回滚 + 黑名单；`cargo test --lib` 145 通过（更新器 16 条）。详见 `docs/48` §10.8。
- **未做**：`update.*` IPC 与事件、迁移 `0006`、`release-runtime` CI job、`ui.ready` 白屏判定、Apple/Windows 代码签名。

## Unreleased — 2026-12-23 FINAL 复审（看板 `rXl8sd`）

- **FINAL 整体验收复审（通过）**：F1–F5 完成后重跑：纯 GUI（`explorer.exe` 启动、GUI 自建 daemon，零 SQL 写入）走通手工注册 CLI → 两节点工作流（plan=产品经理 / build=前端）→ 团队选用两岗位 → 需求绑定修订 → 迭代/任务与 2 正 2 负岗位资格领取 → 真实 ACP 分发 `run-m0-3c6ecb389af6cad0-1`（completed，6.0s，`stop_reason=end_turn`，模型 `deepseek-v4.1-flash`，回答 `MAESTRO-FR-OK`）→ 重启读回一致；AC-2 岗位内容四方一致，AC-3 门禁（前端 113+65、desktop lib 129、契约 154/62/258；既有基线红灯单列），AC-4 beat.1 产物校验和一致。复审报告 `evidence/final-rerun/README.md`，详见 `docs/iterations/M3-session.md` §12.13。
- **测试修复**：`src-tauri/desktop/tests/supervisor_live.rs` 的 `tc025_tc106_live_daemon_bridge_delegation_and_shutdown` 硬编码契约版本 `1.10.0`，改为 `1.11.0`（F3 契约升版时遗漏），单测与整包重跑通过（仅余 3 项既有 lock 基线红灯）。
- **发布说明**：已发布 `0.0.1-beat.1` 产物（tag `9bed7a8`）不含 F1–F5；如需交付修复需另切 prerelease（建议 `0.0.1-beat.2`，发布时间待负责人确认）。

## Unreleased — 2026-12-23 后续修复（F5）

- **F5 模型回答回收**：非沙箱环境 CodeBuddy CN CLI 已恢复，真机 GUI 自建 daemon 分发 `run-m0-8679902746b05196-5` 终态 `completed`（7.0s，`stop_reason=end_turn`，模型 `deepseek-v4.1-flash`/`auto`，`assistant_text="MAESTRO-F5-OK"`，无错误码、`quota=null`）；重启 GUI 后点击会话记录读回一致。PASS，见 `evidence/followup-f5/README.md`。

## Unreleased — 2026-12-23 后续修复（F4）

- **F4 GUI 自建 daemon 子进程 exit 5 定界**：`acp.rs` 增加失败有界诊断（spawn 元数据/退出码/stderr 尾部，逐次独立临时文件并清理），协议与 IPC 契约不变。沙箱内 `os.startfile` 启动仍复现 exit=5（stderr 空）；改由 `explorer.exe` ShellExecute 真正脱离工具链沙箱后，GUI 自建 daemon 正常拉起 ACP 并完成 `run-m0-8679902746ba6fe4-4`（completed，30.0s，`stop_reason=end_turn`，模型回答 `MAESTRO-F4-OK`）。结论：exit 5 属 WorkBuddy 工具链沙箱环境边界，非 Maestro 缺陷。PASS，见 `evidence/followup-f4/README.md`。

## Unreleased — 2026-12-23 后续修复（F3）

- **F3 需求修订绑定 / 节点岗位版本 / 手工注册 CLI**：契约 1.10.0 → 1.11.0（154 命令 / 62 事件 / 258 `$defs`），additive 新增 `workItem.bindRevisions`、`workflow.setNodeRole`、`cli.register`，补齐 Tauri ACL 与界面入口（工作流库节点岗位、需求工作台绑定修订、启动与资源手工注册 CLI）。真机 GUI 全程不直接改数据库走通团队/工作流/需求/绑定/任务领取/分发链路，PASS，见 `evidence/followup-f3/README.md`。

## Unreleased — 2026-12-23 后续修复（F2）

- **F2 ACP 文本收集与拒答展示**：`push_text()` 仅收 `agent_message_chunk`，prompt 回显不再被当作回答；拒答详情独立落执行日志并在结果卡显示。真机 run 14 验收 PASS，见 `evidence/followup-f2/README.md`。

## Unreleased — 2026-12-23 后续修复（F1）

- **F1 术语统一**：用户可见界面与产品文档中的「角色」统一为「岗位」（岗位库、岗位资格、所需岗位版本、内置岗位）；代码标识与线协议保持 `role.*` 不变。岗位库新增岗位名称/来源列，内置岗位只读标记与禁用发布，自建岗位可新建/发布。真机 GUI 验收与门禁 PASS，见 `evidence/followup-f1/README.md`。

## V0.0.1-beat.1 — 2026-12-22 内置岗位 prerelease（客户端版本 0.0.1-beat.1）

- **版本**：产品版本 `0.0.1` → `0.0.1-beat.1`（合法 semver prerelease，规范化自旧写法 `0.0.1beat.1`）；对应 tag `v0.0.1-beat.1`，产物文件名版本字符串同步为 `0.0.1-beat.1`。`src/package.json`、`src-tauri/desktop/tauri.conf.json`、`src-tauri/Cargo.toml`、`src-tauri/desktop/Cargo.toml` 及两份 `Cargo.lock` 同步；既有 `v0.0.1` 正式版保留不覆盖。
- **S1-I 契约与 schema 升版（additive-only）**：`contracts/schema.sql` 的 `role_versions` 新增 `prompt` / `execution_rules` / `skill_catalog`（NOT NULL DEFAULT ''）与可空 `builtin_key`；迁移 `0005_v1_4_to_v1_5.sql` 幂等升 schema 1.4.0 → 1.5.0；契约 1.7.0 → 1.8.0，无删除、命令数不变。
- **S2-I / S2-A 10 个内置岗位与只读边界**：`data/builtin-jobs/v1.0.0.json` 定义 10 个岗位 × 9 字段；`db.migrate` 成功后事务内按 `builtin_key` 幂等 seed 到 `role_definitions`（`builtin:<job_key>`）与 `role_versions`（version_no=1，published），删除内置角色可按新版本恢复且不触碰用户角色；`role.publish` 在 IPC 边界拒绝内置角色（`built-in roles are read-only`）且不占幂等键。
- **S3-I / S3-A `builtinJob.adopt`（契约 1.9.0）**：单事务写入 `employee_profiles` / `employee_role_qualifications` / `team_version_members` / `team_member_role_qualifications`；校验岗位已发布且未归档/废弃、团队为 draft、同团队不重复选用；拒绝不占幂等键，同 key 重放返回存储结果；新增事务中途失败回滚测试（四表回滚、幂等行 failed、同 key 重试成功）。
- **S4-I 团队搭建 UI 与命令（契约 1.10.0）**：新增 `builtinJob.list`（10 岗位 13 字段按 job_key 升序）、`team.get` 返回 `members`、`team.removeMember`（仅 draft、级联删成员资格、保留员工/角色/模板）；团队库页面提供内置岗位只读详情（prompt / execution_rules / skill_catalog 三段）、选用与重复禁用、成员表与移除、零成员草稿；研发计划新建任务支持可选 `required_role_version_id`。契约终态 1.10.0 / 151 命令 / 62 事件 / 252 `$defs`。
- **S4-A 真机 GUI 验收**：实机走通启动 → 团队库新建草稿 → 选「产品经理」生成员工并加入团队 → 任务节点所需角色版本 `builtin:product_manager:v1`；10 岗位全部可选、三段只读、重复选用禁用、错误态回滚无脏数据；侧栏固定/仅内容区滚动/14 导航/AX 精确点击无回归（截图 `evidence/builtin-jobs-s4/`）。
- **门禁**：前端 `pnpm typecheck` / `lint` / `test`（110 + 组件 63）/ `build` 全绿；desktop `cargo fmt --check`、`cargo clippy --all-targets -- -D warnings`、`cargo test --lib`（124 passed）与 `cargo build --release` 通过（并修复 S2-I 遗留的 `needless_borrows_for_generic_args` clippy 告警）；Python 守卫 `test_document_contracts` / `test_schema_invariants` / `test_doc_encoding` / `test_task_readiness` / `test_client_validation_contracts` 全绿（`test_ci_plan_sync_guard` 的 cargo-lock.sha256 失配为既有基线红灯）；真机 smoke 确认 Diagnostics 显示 Version `0.0.1-beat.1`、Contract `1.10.0`、启动扫描与 Daemon 连接正常（`evidence/s5-version-smoke/`）。
- **FINAL 整体验收（看板 `rXl8sd`，2026-12-22）**：整体判定**不通过**（AC-2 内容完整性 / AC-3 全量门禁 / AC-4 产物文档一致性 / AC-5 报告 PASS；**AC-1 真机端到端 FAIL**）。已真机 GUI 走通团队（产品经理 + 前端）→工作流→需求→迭代/任务→角色资格领取正负例→真实 ACP 分发 run `run-m0-0d3f693dff1439ea-12`（`completed`/`stop_reason=refusal`）→重启读回一致；未 PASS 原因：需求修订绑定已发布工作流/团队、节点 `required_role_version_id`、Windows 手工注册 CLI 在应用内无入口（验收以备份后直接 SQL 补齐）；GUI 自建 daemon 在本机启动 ACP 子进程即以退出码 5 退出（需 `--daemon` 独立发布 + GUI attach，根因待查）；CodeBuddy CN `session/prompt` 返回 `refusal` + `Internal error (code=-32603)` 无模型文本（外部账号/配额）；另发现 `acp.rs` `push_text()` 把 `user_message_chunk` 当 `assistant_text` 的缺陷。报告 `evidence/builtin-jobs-acceptance/README.md`，详见 `docs/iterations/M3-session.md` §12.7。
- **发布**：推送 tag `v0.0.1-beat.1` 触发 `.github/workflows/release.yml`（macOS x64/aarch64 `.dmg`/`.app.tar.gz` + Windows x64 per-user `.msi` + 三份 SHA256SUMS；Release 非 draft，标记遵循 workflow 现有逻辑；签名沿用 macOS ad-hoc / Windows 未签名）。既有 `v0.0.1` Release 不覆盖。**Windows MSI 预发布版本映射**：WiX bundler 要求 MSI `ProductVersion` 纯数字（拒绝 `0.0.1-beat.1` 中的 `beat`），`deploy/windows/tauri.bundle.override.json` 增加 `bundle.windows.wix.version = "0.0.1.1"`（保留最小子集：`wix.template` + `wix.version`），`build-installer.ps1` 运行时按同一映射从 `tauri.conf.json` 派生，`tests/test_installer_smoke.py` 校验两者一致；应用版本/二进制内嵌版本/产物文件名仍为 `0.0.1-beat.1`。首轮 release 流水线（run `51065015887`，tag 指向 `982537b`）Windows MSI 因此失败；修复提交 `9bed7a8` 后 tag 移至该提交重跑 run `51069445067`：三个 job（Windows MSI、macOS x64、macOS aarch64）全部 success，Release 8 个产物刷新（`Maestro-Desktop-Client_0.0.1-beat.1_{x64,aarch64}.{dmg,app.tar.gz}`、`Maestro-Desktop-Client_0.0.1-beat.1_x64.msi` 与三份 `SHA256SUMS-0.0.1-beat.1-*`），二进制内嵌 commit `9bed7a8c89007f438caa266adaad6e798b915d21`；S5-A 验收四判据 PASS（详见 `docs/iterations/M3-session.md` §12.6）。

## V0.0.1-ui-parity — 2026-12-20 对齐 V3.2 原型组件层与页面结构（不改发版产物）

- **背景**：负责人反馈 UI 与 `docs/prototype/maestro_v3_2_prototype.html` 差距大。逐项比对确认差距分三层：外壳骨架（前序已对齐）、组件设计系统、页面结构与交互。本次按负责人确认的"组件 + 页面结构"范围对齐，数据缺口按"显示占位符"处理。
- **组件设计系统**：把原型 79 个视觉类移植为 `.maestro-shell` 作用域的 `mv-*` 类（head/sub/notice/grid/card/stat/badge/progress/stepbar/dot/avatar/tag/pilllist/member/cli-card/scanlist/mono/item/kv/flow/node/tabs/scantop/field 等），补齐原型配色变量（green/amber/red/purple 的 bg 与 text）。antd 内部不受影响。
- **启动页**：按原型 `scanPage` 重排为 head + notice + 四统计卡 + 两栏卡片网格（左：CLI 卡片网格 + 本机资源池徽章 + Provider 表；右：启动后准备顺序进度列表 + 核心 notice）。CLI 版本/来源等契约无字段显示「—」（不伪造）；发现/可用/异常等数字仍取真实扫描。不可分配行仍过滤。
- **需求页**：按原型 `workItemsPage` 加 head + 四统计卡（全部/进行中/待开始/已完成，真实计数）+ notice；三个业务 Card 叠加原型卡片视觉。表单、看板、分发、会话与所有真机依赖文本原样保留。
- **其余真实页**：团队库/工作流库/员工档案/角色库/产物与事件/研发计划/工作区与集成/缺陷与返工统一加 `maestro-page` 与 `mv-card` 视觉类；数据绑定与按钮文本不变。
- **门禁**：前端 typecheck/lint/build 通过，测试 37/37；真机 smoke `evidence/prototype-ui-smoke/` 15 步全 PASS（head `d0fc6586`），导航/表单精确点击无回归。启动页真机截图 `evidence/prototype-ui-smoke/startup-page.png` 确认原型结构呈现。契约/版本号未变，Release v0.0.1 产物未重建。

## V0.0.1-shell-fix — 2026-12-20 外壳布局细化（滚动归属 + 启动页过滤，不改发版产物）

- **滚动归属**：外壳从 `minHeight:100vh`（随内容增高、窗口级滚动、侧栏跟着滚）改为视口锁定 `height:100vh; overflow:hidden`；侧边栏与顶栏固定，横向/竖向滚动条都只作用于右侧内容区（`.maestro-main{min-width:0}` + `.maestro-content{min-width:0;min-height:0;overflow:auto}`）。移除 `App.tsx` 内联 `minHeight` 并给内层 Layout 加 `maestro-main` 类。真机截图确认侧栏 daemon 状态与顶栏在内容滚动时保持固定。
- **启动页过滤**：`StartupCliPage` 表格只渲染 `assignable==="yes"` 的安装，隐藏"可分配=no"的条目（典型为 `enabled:false`/`adapter_state:unsupported`）；统计卡（发现数/可用数/异常数）仍取真实扫描结果不变。新增组件测试锁定"不可分配行不渲染、真实计数不变"。
- **门禁**：前端 typecheck/lint/build 通过，测试 37/37（新增 1 项）；真机 smoke `evidence/scroll-filter-smoke2/` 15 步全 PASS（head `a052884a`），布局与过滤改动无回归。
- 本改动不改 Rust/契约/版本号，Release v0.0.1 产物未因此重构建。

## V0.0.1-shell — 2026-12-20 外壳布局对齐 V3.2 原型（不改发版产物）

- **背景**：负责人反馈 3.3 原型与 MVP 实现相对 `docs/prototype/maestro_v3_2_prototype.html` 视觉/布局差异大；确认处置方向为"延续 V3.2 布局结构"。原型 README 明确两原型均为交互示意、实现以 `docs/03`/`docs/24`/`contracts/` 为准，本次仅对齐视觉层，不改功能、数据绑定、契约与版本号。
- **外壳**：`navigation.ts` 给 14 项导航加纯展示分组元数据（`NAV_GROUPS` 四组：工作入口/团队资产/研发协作/记录与治理）与字形；标签、路径、顺序、数量不变（TC-001 冻结）。`App.tsx` 侧边栏改为品牌 mark + 分组菜单 + 图标 + 启动项真实 CLI 计数 badge + 底部 daemon 连接状态；顶栏改为面包屑 + 导航搜索框（仅过滤渲染层，不改 NAV_ITEMS）+ ↻ 刷新。`styles.css` 引入原型配色变量与外壳视觉规则。
- **内容区**：启动页/需求页加 `maestro-page` 类，套用原型页面头（h1+副标题）、四列统计卡网格与 card/table 卡片视觉；所有数字仍来自真实 IPC，不使用原型 mock 数据。
- **无障碍/真机兼容**：图标与计数用 `aria-hidden` 的真实 `<span>` 而非 CSS `::before`——WebKit 会把 generated content 折入 AX title，导致真机脚本精确点击 `"需求工作台"` 失败；改回后 AX 树 title 为纯文本，smoke 恢复全绿。
- **门禁**：前端 typecheck/lint/test（36/36）/build 全绿；真机 smoke `evidence/layout-v32-smoke-final/` 15 步全 PASS（两次截图留存）；本改动不改 Rust/契约，Release v0.0.1 产物未重建（属后续发版决策）。

## V0.0.1 — 2026-12-19 首个正式客户端发版（GitHub Release 自动构建）

- **版本号收敛为 `0.0.1`**：`src/package.json`、`src-tauri/desktop/tauri.conf.json`、`src-tauri/Cargo.toml`、`src-tauri/desktop/Cargo.toml`（含两份 `Cargo.lock`）从 `0.1.0` 改为 `0.0.1`，与 GitHub 上既有 `v0.0.1-beta.1~4` 预发布系列连续；直接绑定版本的可运行测试/脚本/安装器命名同步（IPC/组件/构建/状态机单测、`m0_acceptance.py`、两个 crate 单测、Windows MSI 命名）。`docs/iterations/**` 中的 `0.1.0` 是历史证据记录，保持不变。
- **macOS 打包配置**：`tauri.conf.json` 的 `bundle.targets` 由 `msi` 改为 `["app","dmg"]`，补 `icons/icon.icns`（由 512 源图经 `iconutil` 生成）与 `macOS.minimumSystemVersion=11.0`。本机实测 `tauri build --bundles app` 产出 17MB `.app`，ad-hoc 签名 `codesign --sign -` 与 `codesign --verify --deep --strict` 均通过；`hdiutil create -format UDZO` 产出 6.1MB `.dmg` 且 `hdiutil verify` CRC32 VALID。
- **GitHub Actions Release 流水线**：新增 `.github/workflows/release.yml`，`push tag v*` 触发，`macos-15-intel`(x64) 与 `macos-latest`(aarch64) 双架构矩阵：checkout → pnpm 依赖/前端构建 → `tauri build --bundles app`（`beforeBuildCommand` 覆盖为空）→ 校验二进制内嵌 tag commit → ad-hoc 签名 `.app` → `hdiutil create` 产 `.dmg` → `.app.tar.gz` + 每架构 `SHA256SUMS` → 幂等 `gh release create/upload`（矩阵并发下 winner 创建、loser 追加，`--clobber` 支持重跑）。刻意绕开 tauri 自带 `create-dmg` 脚本（`find_mount_dir` 的 `grep -E` 对未转义设备名在部分 macOS 上失败），改用 `hdiutil` 确定性产包。`ci_plan_sync` 守卫只比对 `ci.yml`，独立 release 流水线不冲突。
- **Windows x64 MSI（同版本补发）**：`release.yml` 新增 `build-windows` job（`windows-latest` + `ilammy/msvc-dev-cmd` 提供 link.exe），复用仓库既有 per-user WiX 方案（`deploy/windows/wix/main.per-user.wxs`，`InstallScope=perUser` + `LocalAppDataFolder`，免管理员权限；TASK-I1.1-012 已真机安装/卸载验证）：resolved config 覆盖 `bundle.targets=[msi]` 与 WiX 模板绝对路径、`beforeBuildCommand` 置空 → `tauri build --bundles msi` → 校验二进制内嵌 tag commit → `Maestro-Desktop-Client_0.0.1_x64.msi` + `SHA256SUMS-0.0.1-windows-x64.txt` → 幂等上传同一 Release。Windows MSI 沿用历史未签名方案（无代码签名证书，与 macOS ad-hoc 同属「无正式签名资产」）；产物追加到既有 `v0.0.1` Release，不新建版本/标签。
- **签名方案**：沿用 M0–M3 既有方案——macOS ad-hoc 签名（`codesign --force --deep --sign -`，无 Apple Developer ID/公证，首次运行需右键打开或移除隔离属性）；Windows MSI 未签名（无代码签名证书，沿用 deploy/windows 历史方案，per-user 安装免 UAC）。两者均无正式签名资产，如需消除系统告警须另配 Developer ID / EV 代码签名证书与公证。
- **门禁**：改版本后 Rust workspace `cargo test --workspace`（全部 crate 全绿）、前端 `pnpm typecheck`/`test`（IPC 89/89 + 组件 32/32）/`lint`/`build`、契约与文档守卫、`m0_smoke.py --skip-build` exit 0 均通过。`ci_plan_sync --check` 的 `cargo-lock.sha256` 失配为 I1.1-orchestration-session.md 已登记的既有红灯（ci-plan.json 为 `# GENERATED` 投影，不手编）。
- **发版**：推送 `main` 后创建 annotated tag `v0.0.1` 触发本流水线；Release 产物包含双架构 `.dmg`/`.app.tar.gz` 与校验和，构建身份 `Maestro Desktop Client 0.0.1`。
- **重发（2026-12-20，同版本）**：将 annotated tag `v0.0.1` 从首版 commit `353fc4f4` 强制移到含 rQO920 修复的 HEAD `3d023938` 并 push，触发 release 流水线全量重建，`--clobber` 覆盖既有 8 个产物（run `50511166507`，三个 job 全 success）。重发产物纳入 `54070ca`（release 隐藏 Windows 控制台 + 启动自动 CLI 扫描）与 `c9e68ac`（冷启动清理 stopped publication 使 daemon 自动拉起、CLI 扫描真正执行）两处修复；三个平台二进制均在 CI 内校验内嵌 commit `3d023938`，各平台 SHA256SUMS 随产物更新。真机 M-S1 七步全 PASS、完整 smoke 15 步 PASS（见 `docs/iterations/M3-session.md` §7）。版本号、签名方案、契约版本（1.7.0 / 148 命令 / 62 事件 / 246 `$defs`）均不变。
- **二次重发（2026-12-20，同版本，纳入 V3.2 UI 对齐）**：负责人要求重新发布 0.0.1 以纳入此前三组 UI 对齐改动。将 annotated tag `v0.0.1` 从 `3d023938` 强制移到 HEAD `760945f1` 并 push，触发 release 流水线再次全量重建，`--clobber` 覆盖既有 8 个产物（run `50650894458`，`build-windows`/`build-macos(x64)`/`build-macos(aarch64)` 三个 job 全 success）。本次产物新增包含：`a052884a`（分组侧栏 + 面包屑/搜索顶栏 + daemon/CLI badge）、`d0fc6586`（滚动收敛到内容区 + 侧栏固定 + 启动页过滤不可分配行）、`760945f1`（V3.2 组件设计系统 `mv-*` + 启动页/需求页/其余真实页页面结构对齐），以及 `fd7620b2`（启动 CLI 扫描前先迁移数据库）。三个平台二进制均在 CI 内校验内嵌 commit `760945f1740ee8ebbeae9b689a5ee91a9b0c5b76`，8 个产物更新时间全部刷新（2026-12-20 16:38–16:41Z），各平台 SHA256SUMS 随产物重建更新，Release 仍为非 draft/非预发布。发布前门禁复核全绿：前端 typecheck/lint/build、测试 37/37，Rust `cargo fmt --check`/`cargo clippy --workspace --all-targets -D warnings`/`cargo test --workspace` 与 desktop 独立工作区 `cargo test` 均通过。版本号、签名方案、契约版本均不变。

## V1.13.0 — 2026-12-18 M0–M3 全部交付（MVP + 三轮快速迭代，真实客户端验收）

M0–M3 按 PLAN-002 v2.0.0 轻量 3 步流程（构建 + 真实客户端演示 + 冒烟回归）交付，均在 2026-12-18 本机提前完成。契约 additive-only：版本 1.7.0 / schema 1.4.0 / 148 命令 / 62 事件 / 246 `$defs` 冻结不变；命令表面 17→68（仅注册契约已声明命令）。所有演示 gate `verdict=PASS` 并留截图/录屏；`scripts/m0_smoke.py --skip-build` 在同候选 exit 0。逐切片证据与决策见 `docs/iterations/M0-session.md`～`M3-session.md`。

- **M0 — MVP 窄闭环 + 持久化（冻结候选 `65296be2`）**：7 项能力（桌面壳启动/退出、CLI 扫描、UI 建需求、真实 ACP 分发一次、回收结果、三态看板、SQLite 重启恢复）在真实客户端 7/7 PASS；`evidence/acceptance/demo/M0-acceptance-demo.mov` 录屏 + 8 截图；`evidence/acceptance/gate.json` 与 `evidence/smoke/gate.json` verdict=PASS。已知问题登记为 M1 待办（看板 `rLGj90`，`docs/12` §5.1、M0-session §4i/§7）。
- **M1 — 会话稳定性与多轮执行（收口候选 `a03034f9`）**：D1 多轮执行（`run_no` 递增、历史保留）、D2 错误/超时恢复（失败终态 + 看板回落 + 幂等重试）、D3 长任务不阻塞（异步分发 + daemon IPC 解耦）、D4 日志可观测（终态/耗时/错误/筛选）+ 验收 Demo。`evidence/m1-d1..d4/gate.json` 全 PASS 并留截图/录屏；冒烟与各切片回归 exit 0。事件去重语义按冻结 id 折叠，记录为约束而非缺陷（M1-session §3）。
- **M2 — 最小角色/团队/工作流/任务领取（收口候选 `81ca9073`，命令表面 17→44）**：D1 角色库、D2 团队/员工库、D3 工作流模板校验与发布、D4 迭代与任务领取/状态流转 + 验收 Demo。`evidence/m2-d1..d4/gate.json` 全 PASS 并留截图/录屏；冒烟 exit 0。
- **M3 — Git Worktree 隔离、产物交接、QA/返工 + 验收 Demo（收口候选 `bd620039`，命令表面 44→68）**：D1 仓库登记 + 真实 `git worktree` 隔离（`c7944dcf`）、D2 产物登记与交接 accept/consume（`eac508d9`）、D3 缺陷登记/分诊与返工轮次状态机/版本并发（`bd620039`）。`evidence/m3-d1..d3/gate.json` 全 PASS 并留截图 + 三段录屏（41/50/67.6MB）；冒烟 exit 0；M3 退出条件核对见 M3-session §3c.6，主线卡 `rmPBh5` 转 done。
- **收口门禁**：desktop `cargo test --lib` 105/105 + `cargo fmt` + `cargo clippy --all-targets -D warnings` 全绿；前端 89 IPC + 32 组件测试、`pnpm typecheck/test/lint/build` 全绿；契约/文档守卫（148/62/246、`test_document_contracts.py`、`test_doc_encoding.py`）全绿。

## V1.12.0 — 2026-12-16 项目暂停与 MVP-first 重排（D-RPLAN-001）
- 维护者决策 D-RPLAN-001：项目暂停，从"文档先行 + 六门全绿"切换到"快速 MVP → 在其上快速功能迭代"。根因是长期只有契约/用例/证据/性能提交，无可运行客户功能；README 仍标注"尚未代表产品代码已实现"，代码停在骨架。
- `.maestro/project-bootstrap.yaml`：`active_iteration_status: paused`，停止 I1.1 领取与新功能分支；schema 枚举新增 `paused`。I0.1 Spike、骨架、契约、用例、证据全部保留为 M0/M1 取材库，不删除不重写。
- 新主线：`PROJECT_BOOTSTRAP → I0.1 → M0 → M1 → M2 → M3 → V1.0 → I1.9 → I2.0`。M0 = MVP 窄闭环 + 持久化（7 项：可启动桌面壳、扫描 ≥1 本机 CLI、UI 建需求、真实分发一次、回收结果、三态看板、SQLite 重启恢复），按天排期 2026-12-16 ~ 12-29；M1–M3 快速功能迭代按周排期。旧 I1.1–I1.8 降级为 backlog 功能池；旧路线存档保留在 PLAN-001 §0.4。
- PLAN-001（docs/12）、PLAN-002（docs/13）重写为 v2.0.0：M0–M3 以轻量 3 步流程（构建 + 真实客户端演示 + 冒烟回归）替代六门全绿 / 每任务独立 CR-QA-ClientVerifier / 新 SHA 全量重跑 / 360 GUI 场景逐条映射；保留"真实客户端演示"为不可替代底线，恢复重流程须另立维护者决策。
- 新增决策记录 `docs/iterations/REPLAN-2026-12-16-session.md`，维护者已批准。


## V1.11.3 — 2026-12-15 macOS 真机全链路跑通：auto 不再被自己的产物判脏

- 第一次在 macOS 本机把 Tier B 链路**真跑完**：`pnpm install --offline` → `pnpm build` → `cargo build --release`（共享 `~/.maestro/cargo-target`）→ `codesign` → 启动真实 `maestro-desktop` → `axctl` 等 `AXWindow` → `AXPress` `Dev / Diagnostics` → 读回 Build 行 → `screencapture` → `gate.json` 过 `gate_record.validate_record`。`exit_code=0`、gate `PASS`；`timings` 实测 `build 186.59s / launch 3.45s / steps 1.14s / total 197.1s`。
- 这轮真跑暴露了一个把 V1.11.2 收益**整个抵消**的缺陷：harness 把 `gate.json`、截图、日志写进 `--evidence-dir`（默认在仓库内），而干净判据用的是全量 `git status --porcelain`——于是**每轮都被自己的产物判脏、每轮都重建**。首轮报告里 `build_decision.reasons` 就写着 `worktree has uncommitted changes`。
- 修法：`build_freshness(..., ignore_paths=...)` 接收本轮 evidence 目录，新增 `dirty_paths()` 逐文件比对（`git status --porcelain --untracked-files=all`，处理 rename、引号路径、目录折叠），只跳过该目录下的条目；`evidence/` 同时写进 `.gitignore`（机器本地产物不入库），`tests/test_doc_encoding.py` 的扫描目录也排除它（编译出的 `axctl` 是无后缀二进制，会把严格 UTF-8 解码守卫打挂）。
- 新增可复用的冒烟场景 `tests/scenarios/CLIENT-SMOKE-01.json`（读 Dev/Diagnostics、截图、再按一次），`AGENT_EXECUTION_GUIDE.md` §10 给出可直接复制的跑法——此前链路只有脚本、没有留下任何固定场景，每轮都要现造。
- `tests/test_client_harness.py` 49 个用例全绿（新增 4 个：只写 evidence 时跳过构建、evidence 之外有改动时仍重建、`dirty_paths` 过滤与 rename 处理、输出目录在仓库外时不影响判据）。

## V1.11.2 — 2026-12-15 客户端验证：共享 target 目录 + `--build auto`

- 定位到“每一轮验证都很慢”的真实原因不是重建本身，而是**每个任务一个私有 `CARGO_TARGET_DIR`**：`desktop` 是独立 workspace、423 个包（`tauri`、`rusqlite` bundled 的 SQLite C 都在里面），TASK-I1.1-017 用的 `D:/maestro-build/client017` 这类目录让 423 个包**每任务冷编译一遍**。`docs/46` §3.7 早就写了要共用 `CARGO_TARGET_DIR`，但这条只停在规范里，脚本没强制。
- `scripts/client_harness.py` 现在强制单机共用一个 target 目录：`--cargo-target-dir` > `$MAESTRO_CARGO_TARGET_DIR` > `~/.maestro/cargo-target`，`cargo` 调用统一带 `CARGO_TARGET_DIR`；`binary_path()` 随之改为从该目录取二进制。
- `--build` 从布尔改为三态：`--build` 强制重建、`--no-build` 完全不建、**省略即 auto**。auto 只在缓存二进制**可被证明**是本 commit 产物时跳过：构建戳（commit + target 目录 + `rustc`/`node` 版本）齐备且 `git status --porcelain` 干净。构建戳只在四步全部成功后写入，构建失败不会留戳——否则下一轮会跳过构建去测一个旧二进制。
- 跳过构建**不等于跳过校验**：启动前仍用 `strings` 复核二进制内嵌 commit 必须等于 `--head`，GUI 侧仍核对 Dev/Diagnostics 的自报 commit。用错二进制出证据比慢更糟，这条没有松动。
- 新增 `timings.{build,launch,steps,total}_seconds` 与 `build_decision.{mode,fresh,reasons}` 落进 `harness-report.json`：`docs/46` §8 的“编译等待占比 <40%”从“未度量”变成可读出的数，省了多少也不再靠感觉。
- `tests/test_client_harness.py` 45 个用例全绿（新增 15 个覆盖 auto/强制/禁用三种模式、脏工作树、commit 与 toolchain 漂移、target 目录漂移、构建失败不留戳、计时落盘、dry-run 不触发探针）。`Runner` 增加 `env` 与 `read_text`，测试夹具改为注入独立 target 目录，不再碰 `~/.maestro`。

## V1.11.1 — 2026-12-15 契约 1.7.0：补上三条状态机边缺失的命令

- 契约 additive-only 升至 **1.7.0**：146 命令 / 61 事件 / 243 `$defs`。新增 `team.deprecate`、`workflow.deprecate`（`$defs/DeprecateAsset` → `$defs/Asset`）、`task.skip`（`$defs/TaskSkip` → `$defs/OperationResult`）与事件 `asset.version.deprecated`。
- 这三条不是新需求，是**用例库反向暴露的契约空洞**：`docs/03` §13.2 / §13.3 / §13.4 把 `deprecated` 与 `skipped` 画进了状态机，`commands.yaml` 里却没有任何命令能走到那两个状态，TC-130 / TC-131 因此只能全红。补的是那三条边本身，不是给用例凑名字。
- 设计上的三个硬选择：`superseded_by_version_id` 显式记录替代关系（不靠「最新版即替代」推断）；`expected_version` 作为并发闸门，废弃与「基于同版本发新版」并发时必有一方 `VERSION_CONFLICT`；`task.skip` 的 `skipped_by` 是枚举而非自由文本，且 `skipped` 与 `cancelled` 是硬分开的两个终态。
- `task.skip` **不挂任何页面映射行**——它没有按钮，与 `executionLog.append` 同属系统级命令，登记进 `case_lint.py` 的 `NO_PAGE_COMMANDS`；同时放宽该脚本的一条规则：系统级命令可被任意页的簇认领，不再强制要求出现在该页映射行内（否则只能给规格硬加一个没人点的按钮）。
- 用例侧：TC-130 声明 `team.deprecate` + `asset.version.deprecated`，TC-131 声明 `task.skip`，TC-112 补 `workflow.deprecate` 与一条边界场景 S05（废弃后仍可按替代版本选用、运行中 Run 不中断）。用例总数 261 → **262**，全部仍为 red——契约先行只证明方法名存在，不证明它被实现。
- 六处载体同步：`commands.yaml`、`events.yaml`、`ipc.schema.json`（标题 + 3 个 `$defs`，并把 `Asset` 的 `deprecated_at` / `deprecated_by` / `superseded_by_version_id` 从「靠 `additionalProperties` 容忍」变成显式声明）、Rust `lib.rs` 与 `supervisor_live.rs` 的版本断言、`EXPECTED_CONTRACT_VERSION`，以及两个守卫里的 146 / 61 / 243 计数。
- `SystemStatus` 三个诊断字段的正式化**本轮不做**，欠账目标从 1.7.0 改为 1.7.1：那要动两处「字段集恰好相等」的守卫，属于独立一轮。三处注释与 `docs/10` 已同步改写，避免文档说 1.7.0 做了、实际没做。

## V1.11.0 — 2026-12-15 用例驱动机制落地与用例库机械化

- 新增 `docs/47_用例驱动开发机制.md`（PROC-002）：用例是可执行单元，任务只是把用例变绿的容器；`docs/46`（PROC-001）相应收窄为任务事务层规范。`AGENT_EXECUTION_GUIDE.md` 升到 V2.4.0-proc2，§6.1 定义五条硬规则，§10 开工检查补上用例守卫。
- 用例库从 13 簇 57 场景扩到 **61 簇 261 场景**，需求 91/91、页面 30/30；新增强制 schema、`scripts/case_lint.py`（结构 + 覆盖 + 九态 + 命令归属）与 `scripts/case_map.py`（四象限缺口），并以 `tests/test_case_library.py` 进 CI。
- 页面状态从「五态」纠正为规格 §12.2 的**九态**并要求全页覆盖。根因是 `case_lint.py` 里一个从未被引用的 `TARGET_PAGE_STATES` 死常量——「五态」出自脚本而非规格，导致 24 页里 17 页与规格不符。CLI 侧五个维度改称「五层状态分离」，与页面九态彻底分开。
- 簇级新增 `commands` / `events` 字段并做双向校验：声明项必须在契约里存在且在该页映射行内，映射行里的每一项也必须至少被一个簇认领。此前契约 143 个命令、60 个事件在用例中提及数均为 0，前端改本地 store 就能让界面断言全部通过。
- 新建需求向导定为**五步**（需求信息 → 工作流 → 团队 → 节点映射 → 预检），工作流与团队必须分屏；补齐 P24–P29 六页原型。
- 新增 TC-128（Work Item 九态）、TC-129（资产失效与跨 Work Item 并发）、TC-130（资产版本 deprecated 与替代链）、TC-131（Node Task 的 skipped 分支）。补用例时发现三处**规格有状态机边、契约无命令**：`team.deprecate` / `workflow.deprecate` / `task.skip`，已按「用例先行 + 缺口登记」处理，记入 `docs/03` §13.4 与 `cases/AUDIT.md`，契约单独一轮补齐。
- 删除仓库根 `todo.md`，异机/人工待办并入 `docs/iterations/<ITER>/<TASK-ID>/`（本次为 `WINDOWS-REVERIFY.md`）；`docs/tasks/tasks.yaml` 的 evidence 引用同步改为迭代目录路径。

## V1.10.1 — 2026-12-06 仓库根即项目根（布局迁移）

- 把 `src/`、`src-tauri/`、`contracts/`、`migrations/`、`scripts/`、`tests/`、`.maestro/` 从 `docs/` 下移到仓库根；根级入口文档（`README`、`BUILD`、`CHANGELOG`、`NOTICE`、`AGENT_EXECUTION_GUIDE`、两个 `START_AGENT`）上移。cargo / pnpm / tauri-cli / rust-analyzer 不再需要 `--manifest-path` 或 `working-directory` 覆盖。
- 扁平化 `docs/docs/*.md` → `docs/*.md`。这一步是功能性的：任务卡与 `tasks.yaml` 的 740 条 `design_refs` 写成 `docs/NN_*.md`，只有在规格位于 `docs/` 且解析基准为仓库根时才成立。
- 任务写入范围、CI 步骤、守卫脚本、`.maestro` 配置值与 JSON Schema 常量统一改为仓库根相对路径；`test_task_readiness` 的 scope 白名单相应更新，`../.github/workflows/` 越界写法随之消失。
- 冻结边界：`docs/spikes/**` 与 `docs/iterations/**/evidence/**` 是"当时在这棵树上实际跑过什么"的记录，**不迁移、不改写**；`ci-plan.json` 重新基于新路径，`ci-run.json`（实际运行记录）保持原样，并在 `note` 中声明该证据描述的是迁移前的树。
- `SHA256SUMS.txt` / `FILE_INDEX.txt` 重算，范围收敛为 `docs/` 文本资产（代码、契约、工具由各自 CI job 与守卫覆盖）。
- 修复一个与迁移无关但阻塞本地回归的守卫缺陷：`test_project_launch_gates` 用"文件是否存在"判断 `local-worker.yaml` 是否被发布，导致每台按 `BUILD.md` 正确配置的机器都是红的；改为判断是否被 Git 跟踪。

## V1.10.0 — 主分支任务领取与完成闭环

- 将 `origin/main:tasks/tasks.yaml` 设为跨机器任务状态唯一权威；废弃独立 `maestro-control` Claim 状态权威。
- 强制执行 main `ready → claimed`、远程 Claim 确认、随后创建功能分支的顺序；未确认前禁止 Worktree/Implementer。
- 实现 PR 合入 main 并确认 Merge SHA 后，必须在 main 更新 `completed`、同步远程并二次确认；未确认前 Controller 不得领取下一任务。
- 新增 DOC-045、Task Claim Schema、主分支 Claim 顺序测试和双 Worker bare remote CAS 测试；同步两台 Agent 启动指令、Agent Guide、编排配置和任务说明。
- 保持 `collaboration_enabled=false`，直到目标 Git Hosting 的真实双机/双 Controller/权限/分支保护/合并队列验证完成；文档与本地 bare remote 测试不代表托管平台已认证。


## V1.9.2 — 2026-12-04
- 将 DOC-040/041/042/043/044 分别升级到与新门禁一致的文档版本；将 Task Execution Plan Schema 升级为 V2，新增机器强制的六类 `verification_matrix`：CR、自动化、集成/契约/回归、真实客户端、适用 E2E/OS/Host、安全/性能/可访问性；每类必须明确 required/not_applicable、角色、理由和证据要求。
- 真实客户端操作 Gate 永远 required，Schema 禁止将其设为 not_applicable；所有其他 not_applicable 必须在开发前填写理由；验证矩阵未通过 Schema 校验不得启动 Implementer。
- 为 128 个任务明确 360 条结构化 AC 与 360 个真实客户端 GUI 场景的逐条映射；场景执行计划必须包含 GUI 前置条件、操作步骤、预期结果、失败/恢复和清理步骤。
- 将新 Head SHA 的验证规则统一为旧证据全部失效、完整必需矩阵全量重跑；修复、客户端验证和迭代级 Demo/Smoke/Regression 形成循环，直至全部通过。
- 新增 TC-109 与自动化 Schema 反例测试，更新 128 张任务卡、任务注册表、两个 Orchestrator 启动指令、Agent Guide、I0.1 章程和所有迭代门禁。

## V1.9.1 — 2026-12-04
- 新增 DOC-044《每迭代真实客户端验证与开发修复全验证闭环规范》：每个研发任务必须由独立 Client Operation Verifier 在真实桌面客户端通过 GUI 操作验证；I0.1 先交付并使用真实 Tauri Spike Client Harness。
- 将开发/修复/验证定义为强制循环：CR、自动化、集成/契约/回归、真实客户端操作和适用专项验证绑定同一个 PR Head SHA；任何修复产生新 SHA 后，旧证据失效，完整必需验证矩阵全部重跑直至通过。
- 所有迭代章程新增任务级客户端验证门禁和迭代级真实客户端 Demo/Smoke/Regression 退出门禁；无证据/Mock/API-only 不得通过。
- 为 128 张任务卡及 tasks.yaml 增加 client_validation、场景 ID、验收映射和证据要求；I0.1 其他 Spike 任务依赖 TASK-I0.1-001 Harness。
- 新增 Client Operation Verifier 工种模板、结构化验证结果 Schema、执行计划验证字段和自动化契约测试。

## V1.9.0 — 2026-12-04
- 修正主 Agent 执行模式：Agent 1/Agent 2 都是 Orchestrator，只负责进度、计划、依赖和子 Agent 调度；禁止主 Agent 直接编码、自审、自测和自行合并。
- 新增 DOC-041《主 Agent 持续调度与 Subagent 编排规范》，定义 Planner、Architect、Implementer、独立 CR、QA、E2E/端测、Integration/Release 等工种及完整流水线。
- 新增 DOC-042《任务细化、决策分级与人类审批边界》和 DOC-043《标准研发工种角色模板与任务路由矩阵》；提供 19 个角色专用 Subagent Prompt 模板；要求先由专业 Subagent 细化任务；普通可逆技术细节不再频繁询问用户，只有明确 D2/D3 门禁才升级。
- 增加 `.maestro/agent-orchestration.yaml` 及 JSON Schema，配置 Subagent Spawn/Join、持续控制器循环、角色隔离、并发和分支生命周期；本机 profile 增加逐项能力探测和 CLI 子进程真实 argv/等待/结果回收配置，禁止 auto-detect 未验证即开工。
- 将人工分配从单个 task_id 扩展为互斥 task_pool；每个主 Agent 在自己的池内持续调度多个任务，任务完成后自动继续下一项。
- 强制功能分支 push/PR 后由独立 CR、QA 和必要的 E2E 子 Agent 对相同 Head SHA 验证；由 Integration/Release 子 Agent 合并，核验 Merge SHA 后删除远端分支和自有本地 Worktree。
- 重写 Agent 1 / Agent 2 启动指令，增加 Host 子 Agent 能力检测；不支持 Spawn/Join 时明确 BLOCKED，不允许主 Agent 自己代做。
- 新增 Subagent Task/Result、Task Execution Plan、Iteration Run Ledger 模板及 JSON Schema；扩展本机 local-worker profile 以记录 Subagent Runtime Launch Mode，并新增自动化协作契约测试。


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
