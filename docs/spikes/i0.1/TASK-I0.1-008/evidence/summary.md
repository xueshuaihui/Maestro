# TASK-I0.1-008 — I0.1 结论汇总与签署包（Evidence Summary）

- 任务：`TASK-I0.1-008`（claim `claim-i0.1-008-a-3ae71775`，epoch 1，dev-machine-a）
- 角色：`adapter_implementer`（Tech Lead 汇总），**不是** `client_operation_verifier`
- 基线：`origin/main` = `0d92c5c19cc15d0acaff3764a8371fa1d2989b09`
- 证据时间：2026-12-06T08:46:32Z（UTC）
- 整体 `status`（`evidence/result.json`）：**PASS（I0.1 收口验证闭环完成）** — 独立 `client_operation_verifier` run `VERIF008-20261206T085748Z-d690` 已在真实 001 Harness（Build 0.1.0 (b542feb)）逐条执行三条冻结场景，3/3 PASS。PASS 不改变能力结论：矩阵仍为 13 条 Unknown、3 条 Unsupported，未升格。

## 1. 问题

I0.1 的 8 项 Spike 各自产出了任务级 `result.json` 与能力级 fixtures，但没有任何一份文件回答"这些结论合起来允许 I1.1 依赖什么、禁止宣称什么"。缺少这份收口物时：

- I1.1 会把"任务 PASS"误读成"能力 Supported"（RISK-009/012 的原始风险）；
- auth 阻断（-32000）、未观测事件（NOT_OBSERVED）、方法不存在（-32601）、未实测平台（Apple Silicon / macOS E2E）容易被文档推导补齐；
- 风险登记簿 RISK-001..RISK-015 没有逐项结论与回退，高风险无法书面接受或明确保留。

## 2. 方法

1. 逐项读取 8 项依赖的 `evidence/result.json`、`evidence/summary.md|SUMMARY.md` 与关键 fixtures（`transport-decision.json`、`host-profile.json`、`capability-matrix.json`、`isolation-matrix.json`、`worktree-behavior.json`、`host-enforcement-matrix.json`）。
2. 把 Planner 的 DoR 草案 `fixtures/conclusions-matrix.json`（`schema .../1-draft`）逐条核对为最终版（`schema .../1`，`draft=false`）：修正 evidence_ref 大小写（001/004 实为 `evidence/summary.md`）、为条目增加 `task_status` 与能力级 `source_status` 的区分、把 002 Named Pipe 的源状态如实记为 `SELF_RUN_OBSERVED`、新增 `i1_1_must_not_claim`。更正明细写在矩阵的 `reconciliation.changes_from_draft`。
3. 以矩阵为唯一数据源写 `adr/ADR-008-i0.1-conclusions.md`（八项结论表 + Unknown/Unsupported 回退 + I1.1 入口条件 + 签署段）。
4. 机器自检：`scripts/check_conclusions_matrix.py` 复算计数、验证无升格、验证每个 `evidence_ref` 真实存在、验证 RISK-001..RISK-015 全覆盖、验证 `i1_1_entry_conditions` 非空。
5. 更新 `docs/docs/17_ADR架构决策与待决事项.md`、`docs/docs/18_风险登记簿.md`、`docs/iterations/I0.1-session.md` 三处索引/记录（只追加章节，不改既有 ADR 行与风险表结构）。

## 3. 结果

### 3.1 结论分布（24 条能力条目 / 15 条风险）

| 结论 | 能力条目 | 风险 |
|---|---:|---:|
| `Supported` | 2 | 0 |
| `PASS` | 6 | 5 |
| `Unsupported` | 2 | 0 |
| `UNSUPPORTED` | 1 | 0 |
| `Unknown` | 13 | 10 |
| 合计 | 24 | 15 |

- `Supported`（2）：Windows Named Pipe + per-user ACL（002，SELF_RUN_OBSERVED 的真实测量）、Session initialize/重启握手（005，1/3/7 中唯一 Supported）。
- `PASS`（6）：001 macOS Harness、009 Windows Harness、003 DSH Host Profile、004 ACP v1 协商、007 worktree 并行隔离、007 guard 拒绝。
- `Unsupported`（2）：002 IPC 帧与 `ipc.schema.json` 偏离（简化 NDJSON）、005 cancel/close/list（-32601）。
- `UNSUPPORTED`（1）：009 的 macOS 端到端回归。
- `Unknown`（13）：Apple Silicon、跨用户 ACL 拒绝、desktop profile、ACP v2-only、`host_verified` 能力、session/new、prompt/completion、permission、resume/load/continuity、真实 Session 路由、真实 Session 隔离、Profile 写入边界、Host 权限强制。

风险侧：`PASS` 5（RISK-006/007/009/012/013），`Unknown` 10（RISK-001/002/003/004/005/008/010/011/014/015），无 `Unsupported`。

### 3.2 Unknown 清单（不得升格）

- **auth 阻断 -32000**：session/new（对照 -32602 仅证明参数 schema）、session/load、restart continuity、session/resume（先 -32602 后 -32000）。
- **-32603 Session not found**：session/prompt（只证明方法存在）。
- **NOT_OBSERVED**：session/update 与 stopReason、request_permission / grant-deny、Profile 写入事件（auto-deny 已配置但从未触发）、006 SC-03 权限事件。
- **NOT_TESTED**：Apple Silicon、ACP v2-only 语义（v1/v2 prompt 差异来自 docs/06 §7 推导）、Gatekeeper 首次启动点击放行、RISK-001。
- **NOT_MEASURED**：跨用户 ACL 拒绝（002，主机无第二 OS 用户）、desktop profile、Artifact 完整性（RISK-014）、团队容量（RISK-008）。
- **NOT_VERIFIED**：`host_verified` / `maestro_enabled`（004 两个数组均为空）。
- **Unsupported 但不得降级**：cancel/close/list 的 -32601；002 的帧偏离（DEVIATION）。

### 3.3 命令与退出码（本次实测，cwd = `<repo>/docs`）

| # | 命令 | 退出码 | 观测 |
|---|---|---:|---|
| 1 | `python3 tests/test_i0_1_evidence.py` | **1**（预期） | 仅剩 4 条诊断，全部指向"待验证轮"：008 `result.status 'NOT_TESTED' must be PASS` 与 CLIENT-TASK-I0.1-008-01/02/03 三条 `status 'NOT_TESTED' must be PASS`。ADR 签署记录已被识别（无 ADR 诊断）。 |
| 2 | `python3 spikes/i0.1/TASK-I0.1-008/scripts/check_conclusions_matrix.py` | **0** | entries=24、risks=15、i1_1_entry_conditions=6、i1_1_must_not_claim=12；无升格、所有 evidence_ref 存在 |
| 3 | `python3 tests/test_doc_encoding.py` 等 10 个文档守卫 | 见 PR 描述 | 9/10 exit 0；`test_project_launch_gates` 因本机存在未跟踪 `docs/.maestro/local-worker.yaml`（机 A 机器身份，已 gitignore）而 FAIL，属已知豁免，未删除该文件 |

## 4. 限制（必须与结论一起读）

1. **客户端 Gate 已由独立验证完成**：verifier run `VERIF008-20261206T085748Z-d690` 在真实 001 Harness 执行 CLIENT-TASK-I0.1-008-01/02/03，3/3 PASS，tested_commit_sha=`b129746…`，8/8 截图 sha256/bytes 复核一致（`.b64` + manifest 入库），脱敏日志已归档。
2. **实现者自测不等于验收**：实现阶段 TC-015/TC-035 只记 `HARNESS_OBSERVED`，TC-105/106/108/109 记 `REQUIRED_NOT_TESTED`；这些在验证轮之后才由 result.json 的 `client_gate_verifier_run` 溯源转 PASS。
3. **门禁由验证轮合法转绿**：实现阶段 `tests/test_i0_1_evidence.py` exit 1（D-10 #3 待验证）；本 state PR 在独立 verifier PASS 后更新 `result.json` 与三场景为 PASS，门禁随之 exit 0——不是通过改状态骗门。
4. **ADR 签署是代理汇总**：签署主体为 `Orchestrator（代理汇总，依据维护者对 I0.1 收口的既有批准：D-7/D-10/D-12/D-14/D-15）`，`Tech Lead / Product 正式签字位：待人工补签`；未虚构自然人签名。
5. **零契约/迁移变更**：`git diff --stat origin/main -- docs/migrations docs/contracts docs/tasks docs/spikes/i0.1/TASK-I0.1-001` 为空；tasks.yaml 与任务卡未改，008 状态仍为 claimed。
6. **跨平台不得合并**：001（macOS x86_64）与 009（Windows x64）各绑定本平台 Head SHA；009 的 macOS E2E 为 `UNSUPPORTED`，001 的 macOS 证据不得外推。
7. **矩阵不是验收证据本身**：`fixtures/conclusions-matrix.json` 是结论汇总输入，AC-01/AC-02 的判定仍由独立 verifier 在 Harness 中逐条核对完成。
