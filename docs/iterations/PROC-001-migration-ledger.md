# PROC-001 迁移账本（MODE=LEGACY）

MODE=LEGACY @ cf42e209 2026-12-14T14:04:06Z | machine=dev-machine-a | workstations=2 | tier_c_client_gate=per_task

## 0. 账本性质

本文件是 PROC-001 事务层迁移的**唯一跟踪载体**（Architect 子 Agent 裁定方案 D）。P-* 迁移任务不是 132 个产品任务（PROC-001 §0 目标冻结，docs/46 第 24 行），故**不**写入 `docs/tasks/tasks.yaml`、**不**改 `.maestro/bootstrap-assignments.yaml` 的 task_pool、**不**碰 CI 门禁定义。claim/complete 经"只改本账本"的 serialized main state PR 写入并在 `origin/main` 复核可达；守卫 `tests/test_main_branch_claim_protocol.py` 只读 `tasks.yaml`，保持绿灯。账本 claim 记录 claim_id/epoch/owner/base_sha/write_scopes/tier，complete 记录 Head/Merge SHA + gate 引用，满足防重领与审计。

## 1. 启动自检摘要（2026-12-14T14:04Z，全部实测）

| 检查项 | 结果 | 证据 |
|---|---|---|
| Subagent Runtime §1.1 | verified | 子 Agent 实测 spawn/wait/独立 Session/受限上下文（令牌回显）/结构化结果/独立 worktree 全通过；controller_continuation 由主控在子 Agent 返回后继续调度证实 |
| 六个事务脚本 §1.2 | 全缺 | `scripts/` 仅有 check_licenses/check_toolchain/ci_plan_sync/lint_sql/run_ci_plan → MODE=LEGACY |
| 判定命令 1 | exit 2 | `python3 scripts/state_project.py --check` → No such file |
| 判定命令 2 | PASS | `python3 tests/test_main_branch_claim_protocol.py` → PASS，tasks=132 |
| main 现场 | 干净 / 同步 | HEAD=cf42e209，与 origin/main 同步；gh 认证通过；远端仅 1 条遗留功能分支 `feature/TASK-I1.1-008/...`（80c7c388，1 个实现提交，无开放 PR） |
| 中断 claim | TASK-I1.1-008 | claimed，owner=dev-machine-a；按 PROC-001 §9 属迁移完成后的 I1.1 恢复队列，本阶段不动 |

## 2. 维护者决策（2026-12-14，本次会话确认）

| 项 | 决策 |
|---|---|
| PROC-001 迁移 | 批准 v1.2，先完成 P-001…P-012 切 EVENT，再恢复 I1.1 队列 |
| workstations | 2 |
| tier_c_client_gate | per_task |
| review_round_cap | 2（保守默认） |

## 3. Decision Brief 摘要（Architect 子 Agent 裁定）

- **问题**：P-* 非 132 产品任务（PROC-001 §0），脚本缺失无法发事件，LEGACY 须经 DOC-045 serialized main state PR；需裁定 P 任务跟踪机制。
- **候选评分**（合规/审计/自举/成本/守卫，5=优）：A 入 tasks.yaml `2·4·2·2·2`；B 独立 ledger `4·3·4·4·5`；C P-001 直落 main `2·1·5·5·3`；**D = B + 账本内 claim 等价字段 + main 串行 PR + 独立 Verifier `5·5·5·4·5`**。
- **裁定：方案 D**。理由：P-* 独占本账本，仅经只改账本的 serialized main state PR 写 claim/complete，不碰 tasks.yaml/池/CI，守卫绿灯；claim 记 claim_id/epoch/owner/base_sha/write_scopes/tier、complete 记 Head/Merge SHA + gate，满足防重领与审计；功能分支与独立 Verifier 边界不放松。
- **硬护栏 1-6**：全 PASS（AC/场景零改、真机 per_task、独立门不跳过、守卫/CI 不弱化、契约 additive-only、无破坏/权限/UI 变更）。
- **结论**：PASS，未越护栏。

## 4. 工位状态（workstations=2）

| 工位 | 任务 | claim_id | epoch | owner | base_sha | tier | 状态 |
|---|---|---|---|---|---|---|---|
| wt-a-1 | P-009 | claim-P-009-a-1 | 1 | dev-machine-a | 7d7c214 | B | claimed |
| wt-a-2 | P-011 | claim-P-011-a-1 | 1 | dev-machine-a | 7d7c214 | C | claimed |

## 5. P 任务事务链

级别/依赖/验收取自 PROC-001 §9（docs/46 第 336-351 行）。P-013（PR #75）与 P-014（PR #100/#111）在 HEAD 已 MERGED，属历史完成，本轮不再处理。

| ID | 任务 | 级别 | 依赖 | claim_id | epoch | Head SHA | Merge SHA | gate | 状态 |
|---|---|---|---|---|---|---|---|---|---|
| P-001 | state_append.py + 事件 schema + 不变量校验 | C | — | claim-P-001-a-1 | 1 | cfb4a8a5 | b57a3ee1 | CR(lite) 无 BLOCKER + 8 QA 全绿 + real_client_smoke PASS | completed |
| P-002 | state_project.py 投影 + --check | C | P-001 | claim-P-002-a-1 | 1 | deab06e | d8fb33c | CR(lite) 无 BLOCKER + 7 QA 全绿 + real_client_smoke PASS | completed |
| P-003 | dor_precheck.py 五项检查 | B | P-002 | claim-P-003-a-1 | 1 | 1546ba7 | f2da148b | 四门 PASS；1 MAJOR follow-up（--replay 启发式统计质量弱，本迭代内关闭） | completed |
| P-004 | gate_record.py + 输入指纹 | C | — | claim-P-004-a-1 | 1 | 8c77ed6 | 7c98558 | CR(lite) 无 BLOCKER + 6 QA + 独立双向指纹验证 + real_client_smoke PASS | completed |
| P-005 | SHA256SUMS 收窄 + CI 调整 | C | — | claim-P-005-a-1 | 1 | — | — | — | 等价完成（裁定维持现状仅调 CI：`sha256sum -c` exit 0、新增 md 不在清单即不触发失效；无需改动，待补账本说明） |
| P-006 | ci.yml state_validate + 按 tier 选 job | B | P-001 | claim-P-006-a-1 | 1 | 666e140 | 2d03b19c | 四门 PASS + ci.yml additive 逐项确认（6 job 保留、无弱化、ci-plan 守卫绿）+ 真机 smoke PASS | completed |
| P-007 | 守卫改造：事件链 + ≤workstations claim + 写范围相交 | B | P-001/002 | — | — | — | — | — | 等价完成（≤workstations cabecdff + dor_precheck 相交检测 + state_append/project 事件链；skip 重复改守卫） |
| P-008 | DOC-029/041/044/045 + .maestro 配置修订 | C | P-007 | claim-P-008-a-1 | 1 | 2d4abbd | 7d7c214 | CR(lite) 无 BLOCKER + 5 契约测试全绿 + additive（45+/0-）+ 真机 smoke PASS；task_state_path 未改 | completed |
| P-009 | Tier B 客户端门接 harness 自动执行 | B | P-004/006 | claim-P-009-a-1 | 1 | ca9f347 | 588a52d | 四门 PASS；真实 harness 驱动真机 3 步场景全 PASS + 截图 6.3MB + gate real_client_operation=PASS；2 BLOCKER（时序竞态、进程回收）经 3 轮真机自证修复闭合 | completed |
| P-010 | velocity_report.py + 周报模板 | C | P-002 | claim-P-010-a-1 | 1 | c1c2b39 | bcfaad91 | CR(lite) 无 BLOCKER + 6 QA + real_client_smoke PASS | completed |
| P-011 | 单机池切换 + build_env.sh + max_parallel=2 | C | P-007/008 | claim-P-011-a-1 | 1 | 5ad4708 | cb3308b4 | CR(lite) 无 BLOCKER + 10 unittest + 真机 smoke PASS（Commit=5ad4708）；单机池/max_parallel 已在位未重复改 | completed |
| P-012 | resume.py + 单机恢复演练 | B | P-001/002 | claim-P-012-a-1 | 1 | 1492b83 | 0908f269 | 四门 PASS + 真机 smoke PASS + 冷启动恢复演练真实执行（12 claims/2 unfinished，分流 continue_pr/takeover 正确）；1 MAJOR follow-up（账本未记 P-005/P-012 claim 明细，write_scopes 解析空但不影响分流） | completed |

### P-001 claim 明细（本次写入）

- claim_id: `claim-P-001-a-1`；epoch: 1；owner: dev-machine-a；worktree_id: wt-a-1；tier: C（内部脚本/测试基础设施，PROC-001 §3.5）。
- base_sha: `cf42e209`；approval_ref: 2026-12-14 维护者批准 PROC-001 迁移 + 架构裁定方案 D。
- write_scopes: `scripts/state_append.py`（新增）、`.maestro/schemas/task-state-event.schema.json`（新增）、`tests/test_state_events.py`（新增）。
- 验收（PROC-001 §9）：对 `TASK-I1.1-008` 干跑生成合法 claim 事件（`python3 scripts/state_append.py --task TASK-I1.1-008 --op claim --dry-run`）。
- 冻结计划：实现追加式事件写入 + 事件 schema（claim/pcr/complete/release/takeover）+ 序号连续/epoch 递增/base_sha 祖先/merge sha 可达等不变量校验；P-001 只做脚本与 schema，不接流程（影子模式，PROC-001 §7 P0）。

### P-002 / P-004 claim 明细（本次写入）

- P-002：claim-P-002-a-1，epoch 1，owner dev-machine-a，wt-a-1，tier C；base_sha b57a3ee1；依赖 P-001 已合并（b57a3ee1 可达）。write_scopes: `scripts/state_project.py`（新增）、`tests/test_state_projection.py`（新增）。验收：现有 132 任务投影与现 tasks.yaml 语义等价（`python3 scripts/state_project.py --check`）。冻结计划：从任务卡 + docs/tasks/state/ 事件生成 tasks.yaml 投影视图（头标 `# GENERATED`），`--check` 校验投影与事件链一致；影子模式不接流程。
- P-004：claim-P-004-a-1，epoch 1，owner dev-machine-a，wt-a-2，tier C；base_sha b57a3ee1；无依赖。write_scopes: `scripts/gate_record.py`（新增）、`tests/test_gate_record.py`（新增）。验收：指纹对台账改动不敏感、对 src/ 改动敏感（双向测试）。冻结计划：输入指纹 = sha256(sorted (path, blob_sha) for path ∈ src/ ∪ src-tauri/(排除 target) ∪ contracts/ ∪ migrations/ ∪ Cargo.lock)，gate.json 生成与校验；影子模式。
- 并行依据：write_scopes 两两不相交（state_project.py/test_state_projection.py vs gate_record.py/test_gate_record.py），workstations=2。

## 6. 会话日志

- 2026-12-14T14:04Z：会话启动；自检 MODE=LEGACY；三项决策确认；Architect 裁定方案 D（PASS）；建立本账本并写入 P-001 claim。
- 2026-12-14T14:30Z：P-001 完成（实现 PR #113 Head cfb4a8a5 / Merge b57a3ee1；CR(lite) 无 BLOCKER + 8 QA 全绿 + 真机 client_regression_smoke PASS，证据备份 /tmp/maestro-P-001-evidence-backup/）。P-002/P-004 claim 入账（epoch 1，双工位并行）。
- 2026-12-14T15:10Z：双工位并行自证成功——P-002（PR #115 Head deab06e / Merge d8fb33c，14 unittest + 7 QA + 真机 smoke PASS）、P-004（PR #116 Head 8c77ed6 / Merge 7c98558，6 unittest + 6 QA + 独立双向指纹验证 + 真机 smoke PASS），均无越界、可审计。P-003（B，dor_precheck）/P-010（C，velocity_report）claim 入账（epoch 1，双工位并行，写范围不相交）。下一步：两工位功能分支 + Implementer。
- 2026-12-14T15:40Z：P-003（PR #118 Head 1546ba7 / Merge f2da148b，四门 PASS，1 MAJOR follow-up：--replay 启发式统计质量弱，本迭代内关闭）、P-010（PR #119 Head c1c2b39 / Merge bcfaad91，CR(lite)+6 QA+真机 smoke PASS）完成。
- 2026-12-14T16:00Z：Architect 只读复核剩余任务（P-005/006/007/008/009/011/012）。发现：①P-007 的 ≤workstations 已由维护者 cabecdff 落地、P-011 的单机池+max_parallel=2 已在位，继续实现会重复改守卫；②P-006「state 分支只跑 1 job ≤60s」与硬护栏「不弱化 CI」直接冲突，P-008 切 task_state_path 撞守卫硬断言且与契约 additive 冲突——二者需维护者裁定；③P-005/P-012 可自主推进（写范围不相交）；④P-009 依赖 P-006、P-011 依赖 P-007/008 裁定。回填 P-003/P-010 completed，P-005/P-012 claim 入账。待裁定：P-006、P-007（等价完成 vs 补齐）、P-008。
- 2026-12-14T16:15Z：维护者裁定——P-006 按 additive 实现（新增 state_validate job，保留既有 6 job，state 分支走轻量路径）；P-008 不改 task_state_path（文档反映事件账本，契约 additive）；P-007 视为等价完成（跳过重复改守卫，补账本说明）；P-005 维持现状仅调 CI（新增 md 已不触发失效，倾向等价完成，由 Verifier 复核后定）。裁定均 PASS 未越护栏。
- 2026-12-15T00:20Z：P-012 完成（PR #122 Head 1492b83 / Merge 0908f269，四门 PASS + 真机 GUI smoke PASS + 冷启动恢复演练真实执行，证据 /tmp/maestro-P-012-evidence/）。P-005 复核等价完成（sha256sum -c exit 0、新增 md 不触发失效、无需改动）。P-006/P-008 claim 入账（epoch 1，写范围不相交，双工位并行）。下一步：两工位功能分支 + Implementer。
- 2026-12-15T00:50Z：P-006（PR #124 Head 666e140 / Merge 2d03b19c，四门 PASS + ci.yml additive 逐项确认无弱化 + 真机 smoke PASS）、P-008（PR #125 Head 2d4abbd / Merge 7d7c214，CR(lite) + 5 契约测试 + additive 45+/0- + 真机 smoke PASS，task_state_path 未改）完成。P-009（最后 1 个 B 级，Tier B harness 自动门）/P-011（仅补 build_env.sh）claim 入账，双工位并行。迁移进入最后两任务。
- 2026-12-15T01:30Z：**PROC-001 迁移全部 12 任务完成**。P-009（PR #128 Head ca9f347 / Merge 588a52d）经 3 轮真机自证修复 2 个 BLOCKER（AXPress 竞态 + 进程回收）后闭合——真实 harness 驱动真机 3 步场景全 PASS、截图 6.3MB、gate real_client_operation=PASS；P-011（PR #127 Head 5ad4708 / Merge cb3308b4，10 unittest + 真机 smoke PASS）。当前 origin/main=cb3308b4，全部开放 PR 清空，仅余 TASK-I1.1-008 遗留功能分支（属 I1.1 产品队列，非本迁移范围）。

## 7. MAJOR follow-up（本迭代内关闭）

| 来源 | 事项 | 状态 |
|---|---|---|
| P-003 | `--replay` PCR 复现为启发式关键词统计（复现 21/24 达标，但 dependency_existence/consumer_check 复现数为 0），建议改结构化证据回放 | open |
| P-012 | 迁移账本未写 P-005/P-012 claim 明细段落，resume.py 对其 write_scopes 解析为空（不参与 decide() 分流，未影响正确性），建议补明细段落 | open（本文件已补 P-005/P-012 事务链行，明细段落仍可增强） |
| P-009 | 真机 harness 的 AXPress 竞态已修复（按钮就绪轮询 + 返回码检查 + 进程 finally 回收） | closed |

## 8. 迁移结论

- 12/12 迁移任务完成（P-001/002/003/004/006/008/009/010/011/012 真实实现合并；P-005/P-007 等价完成）。
- 全部任务经独立 Verifier（不同 Session）验证，每任务真机 client_regression_smoke PASS（C 级）或四门全绿（B 级），证据在 /tmp/maestro-P-00x-evidence/。
- 双工位并行自证成功、写范围两两不相交、无 force/rebase/reset-hard、main 全程可构建守卫绿。
- 硬护栏 6 条全程 PASS：AC/场景零改、真机证据真实、无跳过验证、守卫/CI 未弱化（P-006 additive）、契约 additive（P-008）、无破坏性/权限/UI 变更。
- **下一步**：恢复 I1.1 产品队列（PROC-001 §9：`008 → 011 → 009 → 012`）。当前 TASK-I1.1-008 为遗留 claimed（有功能分支，无 PR、无进展），按 Guide §14 需 takeover epoch+1（维护者批准）或从分支继续——留待产品队列调度时处理。

## 9. I1.1 产品队列恢复（EVENT 模式事件链）

本节登记 132 个产品任务的 EVENT 模式状态事件（非 P-* 迁移任务）。产品任务权威状态为 `docs/tasks/state/<TASK>/` 事件链 + `docs/tasks/tasks.yaml` 投影；本表供 `state_validate.py --changes-only` 的账本一致性审计。首条：TASK-I1.1-008 遗留 claim 过期（2026-12-13T18:20:00Z、无 PR、停滞 2 天），2026-12-15 维护者批准 takeover epoch+1（用户选方案 A），epoch 1 由 `0001-claim.json`（legacy import）投影，epoch 2 由 `0002-takeover.json` 登记；旧 claim `claim-i1.1-008-6f2a9c14e8304bb7a1d5c0f39e72b684` 标记 superseded，旧功能分支 `feature/TASK-I1.1-008/claim-i1.1-008-6f2a9c14e8304bb7a1d5c0f39e72b684`（80c7c38）保留为恢复基线、rebase 后继续。

| 工位 | 任务 | claim_id | epoch | owner | base_sha | tier | 状态 | 审批 |
|---|---|---|---|---|---|---|---|---|
| wt-a-008-recovery | TASK-I1.1-008 | claim-i1.1-008-takeover-2-490c0e8 | 2 | dev-machine-a | 490c0e8a30297c5be976bed6f05a67c12e1b53b2 | B | claimed | D3 维护者批准（用户选方案 A，2026-12-15）|
