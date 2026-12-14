# PCR-I1.1-003-001 — TASK-I1.1-003 证据写范围最小扩容（D2，自主裁定）

| 属性 | 值 |
|---|---|
| 决策 ID | PCR-I1.1-003-001 |
| 决策级别 | D2（写范围扩容；AC/客户端场景/契约均不变） |
| 裁定者 | 独立 Architect / Tech Lead 子 Agent（用户 2026-12-12 最高优先级授权） |
| 基线 | `origin/main@67fc748469d37c36bde045e0b5da0d74d2abfc53` |
| 任务 | TASK-I1.1-003（claim `claim-i1.1-003-f82995ce-2106-48ba-9310-792003839611`，epoch 1） |
| Brief | `/tmp/maestro-decision/TASK-I1.1-003-SCOPE-20261212/DECISION-BRIEF.md` |
| Ruling | `/tmp/maestro-decision/TASK-I1.1-003-SCOPE-20261212/RULING.md` |

## 1. 问题

003 的冻结 `write_scopes` 只有 `src-tauri/crates/maestro-daemon/` 与 `src-tauri/crates/maestro-application/`（`docs/tasks/tasks.yaml:1362-1364`），但 DOC-044/045 与六门流程要求把执行计划和六门证据归档进仓库，并在 completion 状态里写入可审计的 `evidence_refs`。若不授权证据路径，CR 的“diff ⊆ write_scopes”判据无法无争议成立；若把证据留在 `/tmp`，则不可复现、不可审计。

## 2. 备选方案与影响矩阵

| 方案 | AC/客户场景 | 证据可审计 | 写范围合规 | CI/guard | 可逆性 | 额外 PR |
|---|---|---|---|---|---|---|
| A 证据视为 process-owned、不入 write_scopes | 无影响 | 中：路径无授权，diff 判据有争议 | 低 | 无影响 | 中 | 0 |
| B state PR 最小扩容 write_scopes + 重算 D-9 hash | 无影响 | 高 | 高（有先例） | 仅文档守卫 | 高 | 1 |
| C 证据仅存 `/tmp`，refs 写外部路径 | 无影响 | 低：不可复现 | 名义高 | 无影响 | 高但证据易失 | 0 |
| **D（裁定）** B + A 混合：state PR 冻结 plan/PCR 并追加 `tests/evidence/TASK-I1.1-003/`；功能 PR 只写原两个 crate 与该证据目录 | 无影响 | 高 | 高 | 仅文档守卫 | 高 | 1 |

## 3. 裁定与理由

采用方案 D。依据：

- 七个已合并任务先例（#49/#56/#70/#62/#65/#74/#79）均把计划/证据提交到仓库；017 明确把证据固定到 `tests/evidence/TASK-I1.1-017/`（见 Ruling §3 的逐 PR 证据表）。
- 范围不足时已有 state PR 精确扩容的先例（#64/#71/#76/#78），均同步 card/tasks/checksum 并刷新 hash。
- `.maestro/schemas/task-claim.schema.json:175-210` 要求 completion 至少三条 `evidence_refs`；仓库内路径才能被 CI 与后续评审复现。
- 方案 C 与“证据归档”目的相悖；方案 A 使 CR 的范围断言失去明确判据。

## 4. 「目标需求不变」论证

- `docs/tasks/tasks.yaml:1350-1352` 的 scope/AC、`:1399-1427` 的 `client_validation`（`required: true`、`client_kind: maestro_desktop_client`、三条 `CLIENT-TASK-I1.1-003-01/02/03`、`real_app_required: true`、禁 mock/API-only/CLI-only）与 `:1433-1436` 的 `acceptance_criteria_items` 逐字未改。
- 任务卡的 AC 段与三条场景未改；冻结计划中的三个场景仍与卡片一一对应。
- 未修改任何命令、事件、schema、migration、CI workflow、guard 或安全边界；没有用户可见行为变化。
- 唯一变化是追加证据目录 `tests/evidence/TASK-I1.1-003/` 作为审计写范围，并按 D-9 重冻卡片 hash。

## 5. 执行义务

1. 本 state PR 追加 `tests/evidence/TASK-I1.1-003/` 到 `write_scopes`，在任务卡 `### Write Scopes` 镜像追加同一行。
2. 按最终卡片 blob 字节重算 `claim.task_spec_sha256` = `ad618dbb4acbf0d7079e5194ddf18358d2081be405298f36446cae580a4fb69a`，并同步冻结计划顶层同名字段。
3. 功能 PR 只允许修改两个 Rust crate 与上述证据目录；六门证据须绑定同一 PR Head SHA。
4. 完成 state PR 再写 `completion.evidence_refs`，指向仓库内证据路径。
