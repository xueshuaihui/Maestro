# Maestro 契约与数据库验证脚本

本目录提供 Maestro 文档基线、任务契约、协作流程、每任务真实客户端验证映射和数据库不变量验证脚本。它们不是产品运行时，而是研发在数据库/契约修改时应纳入 CI 的 smoke/contract harness。

## 运行环境
- Python 3.11+
- SQLite 3.35+（Python 自带 sqlite3 即可）
- `test_schema_invariants.py` 和 `test_migration_v1_1_to_v1_2.py` 仅使用 Python 标准库。

## 执行
从文档包根目录运行。文档契约检查需先安装 `tests/requirements.txt` 中的 PyYAML 与 jsonschema；数据库不变量和迁移脚本只使用 Python 标准库。

```bash
python -m pip install -r tests/requirements.txt
python tests/test_document_contracts.py
python tests/test_task_readiness.py
python tests/test_doc_encoding.py
python tests/test_project_launch_gates.py
python tests/test_bootstrap_assignments.py
python tests/test_agent_orchestration_contracts.py
python tests/test_client_validation_contracts.py
python tests/test_git_collaboration_contract.py
python tests/test_hosting_profile.py
python tests/test_i2_contracts.py
python tests/test_schema_invariants.py
python tests/test_migration_v1_1_to_v1_2.py
python tests/test_migration_v1_2_to_v1_3.py
python tests/test_migration_v1_3_to_v1_4.py
python tests/test_git_ref_cas.py
```

文档契约脚本校验 YAML/JSON Schema 引用、IPC 命令幂等性、任务与任务卡一一对应、依赖无环、需求追踪、P00–P29 页面映射、Markdown 本地链接，以及可用时的原型 JavaScript 语法。

第二条脚本在全新内存数据库执行当前 `contracts/schema.sql`，验证 Team/Role/Run/Revision/Assignment/Workspace/Session/Binding/Attempt/Lease/Defect/Rework/Handoff/Artifact 等跨聚合不变量，包含正向和预期拒绝的反向用例。

第三条脚本用 `fixtures/schema_v1_1.sql` 创建代表性旧库，运行升级前只读 preflight，再执行 V1.1→V1.3 migration，检查依赖边、Claim、Node Task Revision、Artifact provenance 的保留和外键完整性；同时构造 `concurrency_limit=2` 的旧库，验证 preflight 会明确拒绝迁移。

真实 DSH/ACP、目标操作系统通知、Tauri 安装包和 Git Worktree 行为仍需在 I0.1/I1.x 的目标设备上进行实机验证；这些脚本不能替代宿主实测。

第四条脚本用 V1.2 Schema fixture 执行 V1.2→V1.3 migration，验证扫描候选兼容、桌面/IDE 客户端注册、豆包资源分类、外键和非法资源类型约束。

## ACP Host × OS 兼容性测试

ACP 测试分为 Adapter Mock、Linux/macOS/Windows CI 和真实 Host Profile 三层，规范见 `docs/39_ACP_Host与操作系统兼容性测试规范.md`。Mock Agent 仅验证 Maestro Adapter 对模拟对端的处理；三系统 CI 仅验证对应 Runner 的系统集成；真实 Host 的 Session、Permission、Resume、Cancel 等能力必须按 Host × OS × 版本独立实测。报告状态采用 PASS/FAIL/UNSUPPORTED/NOT_TESTED/BLOCKED，禁止将 Mock PASS 复制为真实 Host PASS。

实现仓库落地时，Adapter 相关 PR 应运行 `cargo test -p maestro-adapters acp::`、Mock Contract Suite 和 Linux/macOS/Windows matrix；真实 Host Smoke 作为 Host 可分配/发布门禁。当前文档包提供测试规范与 CI 样例，不声称已经实现产品运行时 Mock Agent 或真实 Host 认证。

## Orchestrator / Subagent 协作契约

`test_agent_orchestration_contracts.py` 验证主 Agent 只负责编排、任务池可持续调度、角色专用模板存在、独立 CR/QA/E2E 和 PR Head SHA/合并/分支清理契约。本地 `.maestro/local-worker.yaml` 需要真实填写运行时探测结果；模板中的 `unknown` 仅表示待测，不能用于启动具体实施。

## 每任务真实客户端验证闭环

`test_client_validation_contracts.py` 检查 128 个任务的结构化 AC 与真实客户端场景一一映射、I0.1 Harness 依赖、每个迭代章程/Session 的客户端验证门禁、Fix 后全量验证规则和 Client Operation Verifier 结构化证据契约。该脚本只证明文档/Schema/任务映射一致；真正的客户端 GUI 操作必须由运行时子 Agent 在真实应用和目标 OS 中执行。


`test_client_validation_contracts.py` 进一步校验每条结构化 AC 与客户端 Scenario 一一映射，以及 Task Execution Plan 中真实 GUI 操作步骤、预期结果、失败/恢复与清理字段。


## V1.10.0 主分支领取/完成闭环测试

- `python tests/test_main_branch_claim_protocol.py`：检查唯一权威文件、main-only 状态顺序、claimed 远程确认前禁止创建功能分支、completed 远程确认前禁止 Claim 下一项、功能 PR 禁止更改任务状态，以及双 Worker 在共享 main 基线上竞争时只有一个领取提交能 fast-forward。
- `python tests/test_bootstrap_assignments.py`：检查 machine_alias 唯一、跨机器 task_pool Task ID 全局唯一、task_id 与 task_pool[0] 一致。
- `python tests/test_git_ref_cas.py`：使用本地 bare remote 验证 main fast-forward 更新并发拒绝；这只验证 Git ref 原子更新语义，不等于 GitHub/GitLab/Bitbucket 的真实 Branch Protection、Merge Queue、App 权限或双机 Host 验收。
- 真实目标 Git Hosting 仍须按 DOC-045 和 I1.9 测试用例进行双机/双 Controller 实测，未实测不得将 `collaboration_enabled` 打开。

- `python tests/test_hosting_profile.py`：验证 Collaboration Config Schema、main-only 状态引用，以及未完成目标 Git Hosting 实测前必须保持自动协作关闭。

## 内置工作流门禁判定引擎测试（S3-I）

- `python tests/test_builtin_workflow_engine.py`：覆盖 `scripts/workflow_engine/`（76 检查项表达式求值、T18 三字段、四态判定与一票否决优先、attempt/H1/H7、R1/R2/R3 与 H1–H17 升级单、7 项能力降级与 H11、8 项只读度量、20 项 preflight 违例注入与退出码、B 流程 red 用例阻断），对应 `cases/workflow/TC-132..TC-135` 与 `TC-138` 的可脚本部分；入口脚本为 `scripts/preflight.py` 与 `scripts/check_evidence_t18.py`。

## 内置工作流 S3-A 独立验收套件（本机留证，随 `evidence/` 被忽略）

- `python evidence/builtin-workflows-s3a/verify_workflow_acceptance.py`：独立夹具验收 TC-132.S01~S09 / TC-133.S01~S06 / TC-134.S01~S06 / TC-135.S01~S05 共 26 场景、237 断言（正向放行 + 反例拦截 + 升级单/否决/停手），不复用 `workflow_engine.samples` 与 S3-I 单测辅助；退出码 0 表示全过。

## 内置工作流 S4-I 前端与只读投影测试

- `cd src && pnpm test`：含 `src/src/features/workflows/workflow-library.test.tsx`（生成目录与源资产逐字段漂移守卫、P06 只读徽标/只读详情/无权限隐藏/离线提示、P07 节点岗位 `blocked` 投影与三段只读模板、P11 门禁/76 检查项/人签/H1–H17/能力/度量）与 `src/src/ipc.test.ts` 的 `builtinWorkflow.list/adopt` 与 `workflow.get` 附加字段契约测试；`cd src-tauri/desktop && cargo test --lib` 覆盖 `s4_i_workflow_get_*`（节点岗位不可用 → `blocked` 指名版本，改绑恢复）。
- `python scripts/gen_builtin_workflow_ui_data.py [--check]`：从 `data/builtin-workflows/v1.0.0.json` 生成/校验 `src/src/features/workflows/builtin-workflow-data.ts`。

## 内置工作流 S4-A 真机 GUI 验收（本机留证，随 `evidence/` 被忽略）

- `evidence/builtin-workflows-s4a/`：`README.md`（截图清单与判据结论）、`gate.json`、`shots/`（27 张 UIA 驱动截图）、`records/{db_compare.json,nav_smoke.json}`、`harness-scripts/`（UIA 驱动、剪贴板输入、采纳与新建脚本）、DB 快照 `maestro-pre.db`/`maestro-mid.db`/`maestro-post.db`；覆盖 P06 采纳/冲突/只读、P07 绑定与 blocked 夹具/改绑恢复、P11 全章节、断连写禁用与输入保留、重启恢复、14 导航与侧栏固定回归。
- `cd src && pnpm test` 中 `workflow-library.test.tsx` 第九组「TC-112.S03 nine states」验证 Refreshing/Conflict/Loading/Empty/Partial Data 态与空态重载按钮；瞬时与无权限态以组件测试为证（真机边界见 `gate.json`）。

## 内置工作流 FINAL 整体验收（本机留证，随 `evidence/` 被忽略）

- `python scripts/m4_builtin_workflows_demo.py`：FINAL 验收入口。在隔离 runtime/DB 上拉起真实 release 客户端 `--daemon`，真实 JSON-RPC 走通 A/B/C/D 四流程（`builtinWorkflow.list` → `adopt` → `workflow.get` → `setNodeRole` → `workItem.create` → 门禁正向 + 反例拦截 + T18/preflight + 幂等重放 + 内置哈希不变）与团队四表采纳/移除/重选；随后运行 18 项 Python/前端/Rust 守卫（日志写入 `--evidence-dir/gates/`），聚合 S2-A/S3-A/S4-A 与本次证据为 48 份 `scenarios/<TC-ID>/gate.json` 及顶层 `gate.json`/`report.json`。退出码 0 = 48/48 PASS 且无守卫失败；支持 `--skip-guards`（仅演示与聚合）、`--no-daemon`（仅聚合）、`--evidence-dir`、`--exe`。默认输出 `evidence/builtin-workflows-final/`。
- `scripts/workflow_engine/demo_fixtures.py`：从 S3-A 独立验收脚本提取的 A/B/C/D 事项夹具构造与流程 runner（`write_a_docs/...`、`a_flow_run/...`、`patch_md/patch_yaml`、`run_preflight`），FINAL 演示输出 `demo/{A,B,C,D}/item_pass`、`item_block`、`t18.log`、`preflight.log`。
- 验证证据：`evidence/builtin-workflows-final/README.md`、`gate.json`（48/48 PASS，373/373 检查）、`report.json`（64/64 演示检查、18 项守卫 rc=0）、`scenarios/`（48 份）、`gates/`（18 份守卫日志）。用例状态：`cases/workflow/TC-132..139` 48 场景已由 red 转 green（`cases/coverage.json` 同步）。
## 工作流可视化交互画布 P12（本机留证，随 `evidence/` 被忽略）

- `src/src/features/workflows/workflow-canvas.tsx`：最长路径分层 DAG 布局（`layoutWorkflowGraph`）与 ReactFlow 画布组件（`WorkflowCanvasView`），支持缩放/平移/适应视图/重置/小地图/拖拽/点选节点；内置模板与草稿状态投影、门禁选项标签、sr-only 节点索引。
- `src/src/features/workflows/workflow-canvas-panel.tsx`：P12 面板（内置流程 / 用户草稿双源切换、节点详情与只读岗位模板、P07 绑定入口）。
- `src/src/features/workflows/workflow-canvas.test.tsx`：布局与画布组件测试（含并行层、环容错、空态、内置模板标签、P07 绑定入口）。
- 真机证据：`evidence/workflow-canvas/README.md`、`gate.json`（18/18）、`shots/`（10 张）、`records/`、`harness-scripts/`、`maestro-pre.db`；验收对象为含 `@xyflow/react@13.1.0` 的 release 客户端 `maestro-desktop.exe`（sha256 `cac67a6b…`）。
