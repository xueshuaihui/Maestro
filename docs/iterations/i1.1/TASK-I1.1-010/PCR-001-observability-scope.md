# PCR-I1.1-010-001 — TASK-I1.1-010 可观测性写范围最小扩容（D2，自主裁定）

| 属性 | 值 |
|---|---|
| 决策 ID | PCR-I1.1-010-001 / RULE-010-001 |
| 决策级别 | D2（写范围/测试命令扩容） |
| 裁定者 | 独立 Architect / Tech Lead 子 Agent（用户 2026-12-12 最高优先级授权） |
| 基线 | `origin/main@1bea02151d80e536c9f622326d738d18e216b33b` |
| Brief / Ruling | `/tmp/maestro-decision/TASK-I1.1-010-SCOPE-20261212/` |

## 1. 问题与裁定

只读 Planner 判 010 DoR = BLOCKED：冻结写范围中的两个 assets 目录不存在，SQLite 目录不覆盖实际 observability 代码；Planner 还自行追加了不存在的第三客户端场景。独立 Architect 产出四方案影响矩阵后裁定 **方案 A：原地最小写范围扩容**，拒绝新前置任务（当前 AC 在本迭代无法满足）与“改题为 Asset 生命周期”（违反冻结文本）。

## 2. 精确追加

`docs/tasks/tasks.yaml` 与任务卡 `### Write Scopes` 同步追加：`src-tauri/crates/maestro-daemon/src/supervisor.rs`、`src-tauri/desktop/src/lib.rs`、`src-tauri/desktop/src/daemon.rs`、`src-tauri/desktop/tests/supervisor_live.rs`、`src/src/shared/api/ipc.ts`、`src/src/features/diagnostics/DiagnosticsPage.tsx`、`src/src/ipc.test.ts`、`docs/11_安全与本地权限设计.md`、`docs/23_运行手册与故障处理.md`、`tests/evidence/TASK-I1.1-010/`。

`test_commands` 同步追加 desktop cargo、pnpm test/typecheck 与六项 Python/CI 守卫；原两条命令保留。

## 3. 目标需求不变

- `title/scope/deliverables/acceptance_criteria/test_ids` 与 `acceptance_criteria_items` 逐字未改。
- `client_validation` 仅保留冻结的 `CLIENT-TASK-I1.1-010-01`、`CLIENT-TASK-I1.1-010-02`；Planner 虚构的 `CLIENT-TASK-I1.1-010-03` 被明确拒绝，不登记、不执行、不写入计划。
- 契约仍为 1.6.0，无字段增删；CI/guard、六门、真实客户端与禁 mock/API-only/CLI-only 要求未变；无破坏性数据或安全边界放宽。
- 唯一变化是让既有 observability 代码与证据路径进入可审计写范围。

## 4. 执行义务

- D-9 按最终卡片 blob 重冻 hash `172274d50cb6c994827ef2450c7833223f0521300e64046c08f1e10b77017d72`；冻结计划 `TASK-EXECUTION-PLAN.yaml` 同值。
- claim PR 把卡片状态镜像为 `claimed` 后必须再次重算并同步 claim hash。
- 功能 PR 六门必须在同一 Head SHA 上完成，G-CLIENT 用真实 Maestro Desktop Client GUI 跑两条冻结场景。
