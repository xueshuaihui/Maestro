# PROJECT_BOOTSTRAP Orchestration Run Ledger

- Iteration: PROJECT_BOOTSTRAP
- Plan Commit: b957b746fec9e824eacf86b22d332c1d18b2d011（`feat: update docs`, 2026-12-05）
- Orchestrator Machine Alias: dev-machine-a
- Controller Role: project_orchestrator
- Task Pool: 空（未分配；`bootstrap-assignments.yaml` 中 `assignments: []`，待 I0.1 DoR 批准与机 B alias 到位）
- Runtime Subagent Mode: native_subagent
- Max Parallel Subagents: 4
- Last Sync SHA: b957b746fec9e824eacf86b22d332c1d18b2d011
- Updated At: 2026-12-05
- Status: BLOCKED_COLLABORATION_PROTOCOL_UNVERIFIED（CI 与分支保护按 D-3 暂缓，claim 协议无法演练；任何任务不得领取，I0.1 不得开启）

> 本 Ledger 记录 PROJECT_BOOTSTRAP 阶段的机器事实、三项审计结论与待维护者决策项。
> 完整报告：基线 `/tmp/maestro-audit/baseline-audit-report.md`；Git Hosting `/tmp/maestro-audit/git-hosting-audit-report.md`；运行时探针 `/tmp/maestro-runtime-probe/20261205T053159Z/`。
> 不含任何 token、密钥或环境变量转储。

## Runtime Probe

探针目录：`/tmp/maestro-runtime-probe/20261205T053159Z`；两个独立子代理分别在 `wt-a/probe-a`、`wt-b/probe-b` 内作业，均以 `result.json` 交付结构化结果。

| Capability | 验证过程（Procedure） | Result | Evidence |
|---|---|---|---|
| spawn | 主 Agent 在同一会话内启动 2 个 native 子代理（probe A/B），各自完成委派任务 | PASS | `wt-a/probe-a/result.json`, `wt-b/probe-b/result.json` |
| wait_or_join | 主 Agent 等待两个子代理结束并读取其结构化结果，未轮询丢失 | PASS | 同上（finished_at_utc 2026-12-05T05:32:21Z） |
| independent_session | 子代理自报无前序对话上下文（A：fresh subagent），身份 token 互不可见（`other_tokens_known: []`） | PASS | `wt-a/probe-a/result.json` → `session_self_report` |
| pass_scoped_context | 每个子代理只收到其 scope 路径 + 单条任务指令，未收到对方的 scope | PASS | 两份 `result.json` 的 `assigned_scope` 互斥 |
| capture_structured_result | 子代理按约定写出 `result.json`（机器可解析 JSON），主 Agent 成功解析 | PASS | `result.json` 内容结构完整 |
| isolated_worktree | 两个子代理分别在 `wt-a`、`wt-b` 独立 worktree 作业，互不覆盖 | PASS | 探针目录树：`wt-a/docs/*`、`wt-b/docs/*` |
| controller_continuation | 子代理返回后主 Agent 继续调度并汇总，会话未中断 | PASS | 本 Ledger 由主 Agent 在子代理返回后产出 |

**诚实记录（限制）：** 文件系统写入隔离 **并非** 由 OS 沙箱强制。子代理 A 向子代理 B 的 worktree 做 canary 跨 scope 写入 **成功（exit 0）**；仅目录删除被拒（`Operation not permitted`，exit 1）。因此隔离依赖"每子代理显式独立 worktree + scope 指令"，并由事后检查（post-hoc inspection）验证，不是内核级强制。此外子代理继承父 cwd（`/Users/xuesh/www/Maestro`），故 worktree 路径必须在指令中显式传入，不能依赖 cwd 推导。

## 审计一：基线审计（Baseline Audit）

- 结论：**17 个套件 15 PASS / 2 FAIL**；引用完整性 PASS（实质断链 0）；中文编码 PASS（0 mojibake）。
- 工作目录：`docs/`；解释器 `python3`（Python 3.13.12）。

| Command | Exit | Verdict |
|---|---|---|
| `python3 tests/test_task_readiness.py` | 0 | PASS |
| `python3 tests/test_document_contracts.py` | 0 | PASS |
| `python3 tests/test_doc_encoding.py` | 1 | **FAIL**（未跟踪的 `docs/.DS_Store` 非 UTF-8；测试未跳过 gitignore 产物） |
| `python3 tests/test_i2_contracts.py` | 0 | PASS |
| `python3 tests/test_project_launch_gates.py` | 0 | PASS |
| `python3 tests/test_agent_orchestration_contracts.py` | 0 | PASS |
| `python3 tests/test_bootstrap_assignments.py` | 0 | PASS |
| `python3 tests/test_schema_invariants.py` | 0 | PASS |
| `python3 tests/test_client_validation_contracts.py` | 0 | PASS |
| `python3 tests/test_git_collaboration_contract.py` | 0 | PASS |
| `python3 tests/test_main_branch_claim_protocol.py` | 0 | PASS |
| `python3 tests/test_hosting_profile.py` | 0 | PASS |
| `python3 tests/test_i0_1_evidence.py` | 1 | **FAIL（预期）**：I0.1 evidence 尚未产出 |
| `python3 tests/test_git_ref_cas.py`（附加） | 0 | PASS |
| `python3 tests/test_migration_v1_1_to_v1_2.py`（附加） | 0 | PASS |
| `python3 tests/test_migration_v1_2_to_v1_3.py`（附加） | 0 | PASS |
| `python3 tests/test_migration_v1_3_to_v1_4.py`（附加） | 0 | PASS |

版本漂移（审计发现，本次已修 1、2）：`AGENT_EXECUTION_GUIDE.md:3` V1.9.2 → V1.10.0（已修）；`project-bootstrap.yaml:3` 1.9.0 → 1.10.0（已修）；`contracts/schema.sql:8` `schema_version` 1.3.0 vs MANIFEST 1.4.0（**未修，超出本轮授权**）。

## 审计二：Git Hosting 审计

- 结论：**BLOCKED**。无法在现有托管状态下启用 claim 协议。
- 事实：repo PUBLIC；main 未保护（`rulesets=[]`，classic protection 404）；0 workflow（Actions 已启用）；`delete_branch_on_merge=false`；仅 1 个人类账号、无 bot/deploy key；token 缺 `workflow` scope；`gh` 以 ADMIN 认证。
- 13 个 merge gate：4 项今天可机器验证（#10/11/12/13），3 项部分可验（#5/6/7），6 项 aspirational，其中 #1/#3/#8 结构性不可满足（单账号禁自我批准；纯文档包无 E2E/真实客户端对象）。
- 关键结论：`main_branch_fast_forward_cas` 需第二身份，单身份下不可能；`test_hosting_profile.py` 当前强制 `cas_verified=true`，使 `serialized_main_update_pr` 也无法诚实启用（D2 待决策）。

## 环境事实（dev-machine-a）

| 项 | 值 |
|---|---|
| OS / Arch | macOS 26.6.2, Intel x86_64（MacBookPro16,1, i7-9750H, 12 core, 16 GiB） |
| git | 2.50.1 |
| node / npm / corepack | v22.23.4 / 10.9.9 / 0.36.0 |
| pnpm | 不在 PATH；`corepack pnpm --version` = 12.5.1 |
| rust | rustc/cargo 1.98.1；rustup 1.29.1（仅 x86_64-apple-darwin） |
| Xcode | 26.5 |
| python3 | 存在（含 PyYAML、jsonschema） |
| gh | 2.x，已认证为 repo owner（ADMIN，scopes gist/read:org/repo） |
| Agent runtime | WorkBuddy 5.12.3，native subagent 模式 |
| 既有安装 | `/Applications/Maestro.app` 已占用 bundle id `com.maestro.desktop` |

**MISSING：** pnpm（PATH）、tauri-cli、aarch64-apple-darwin target、go、cmake、pkg-config、Homebrew、pytest、yarn、codesigning identity、**任意 Agent CLI**（claude/codex/cursor-agent/gemini/qwen/opencode/aider/crush 全无，无 ACP-capable 二进制）。

## 维护者决策项状态（Maintainer Decision Matrix，更新于 2026-12-05）

| ID | 决策 | 当前状态 | 一句话理由 | 阻塞对象 |
|---|---|---|---|---|
| M-1 | 仓库可见性（PUBLIC → PRIVATE?） | **ACCEPTED-RISK**（D-2） | 维护者决定继续 PUBLIC，把"全部文档公开可读"作为已接受残余风险；隐私门禁**未**被满足 | 安全合规、能否公开协作 |
| M-2 | CI + `workflow` scope（`gh auth refresh -s workflow`） | **DEFERRED**（D-3，"暂不做"） | 不建 CI，token 仍无 `workflow` scope，required-check 类门禁无机器证据 | Gate 2/5/9 等 required-check 类门禁 |
| M-3 | 分支保护策略（PR 必需 + enforce_admins + 0 approvals） | **DEFERRED**（D-3，"暂不做"） | main 仍无任何保护（`rulesets=[]`），claim 前置条件不变 | 协议 §10、Gate 1/6 |
| M-4 | 机 B 的 machine_alias（预期领 TASK-I0.1-002/007） | **PENDING**（D-5） | 仍未提供，任务池保持空，计划分区未获批准 | 双机 assignment 完整性与池互斥 |
| M-5 | Agent CLI / ACP 目标 host 与凭据 | **RESOLVED-BY-MAINTAINER**（D-4） | 目标 host 定为 WorkBuddy Code CLI（`codebuddy`）；本机尚未安装，I0.1-003 须先做 D2 卡修订 | 独立 CLI 进程模式的 I0.1 ACP Spike |
| M-6 | D2：`test_hosting_profile.py` 的 `cas_verified` 语义（改为仅在 `main_branch_fast_forward_cas` 时强制）vs 保持现状 | **PENDING** | 本会话未决议，`serialized_main_update_pr` 仍不能诚实启用 | `serialized_main_update_pr` 能否诚实启用 |

## Maintainer Decisions (2026-12-05)

维护者在本会话就上述矩阵作出的正式决策，编号 D-1～D-5。以下内容为本阶段的权威记录；与旧表述冲突时以本节为准。

### D-1 合并 PR #4 并继续（已批准）

- 决定：合并 PR #4（`bootstrap/project-init`）后继续 PROJECT_BOOTSTRAP。
- 执行边界：合并由维护者本人执行；本 Steward 会话**不合并**、不改仓库设置，仅把本会话证据以新提交追加到同一 PR。在该提交合入前，PR #4 保持 open。

### D-2 仓库保持 PUBLIC（ACCEPTED RISK，非"已解决"）

- 决定：仓库可见性维持 PUBLIC。
- 这是**维护者已接受的风险**，不是已关闭的门禁：所有产品需求、架构文档、任务卡与风险登记对公众可读；任何既往的公开暴露须视为**已披露**（already disclosed），后续按"已公开"处理其影响。
- 隐私门禁**未被满足**；不得在任何产物中声称隐私合规、隐私已处理或该项已关闭。

### D-3 CI 与分支保护暂缓（DEFERRED，"暂不做"）

- 决定：暂不搭建 CI、暂不开启 main 分支保护。
- 直接后果（不可软化）：
  - `docs/.maestro/collaboration.yaml` 保持 `collaboration_enabled: false` / `claim_mode: disabled`；
  - DOC-045 的 claim 状态机无法被真实演练（无 required checks、无保护分支，且单身份下 writer≡reviewer≡merger）；
  - 因此**任何任务都不得被领取**，不得创建任务功能分支或 worktree，I0.1 **不能**开；
  - 控制器停在本 Ledger 头部记录的 `BLOCKED_COLLABORATION_PROTOCOL_UNVERIFIED`，直到 (a) 完成。

### D-4 I0.1 ACP Spike 的目标 Agent Host = WorkBuddy Code CLI（非 DSH）

- 本机实测（dev-machine-a）：`codebuddy` **不在 PATH**；`~/.codebuddy`、`~/.npm-global`、`~/.local` 下无任何 `codebuddy*` 二进制；仅残留运行时状态 `~/.codebuddy/{diagnostics,logs/memwatch}`（末次日志活动 2026-12-03）。
- 上游能力（文档化，非本机实测）：`codebuddy --acp` 默认以 **stdio NDJSON** 启动 ACP server，`--acp-transport streamable-http` 为替代传输；另有 `codebuddy agents --json`、`codebuddy -p`、`codebuddy -r <id>`、`codebuddy daemon start|stop|status`。
  来源：<https://www.workbuddy.cn/docs/cli/acp>、<https://www.workbuddy.cn/docs/cli/cli-reference>。
- 影响：TASK-I0.1-003 现有表述（"DSH CLI 安装与启动命令探测" + "DSH Host Profile"）已与所选 host 不匹配，**须先完成 D2 卡修订**（标题、交付物、AC 措辞）才可执行。
- 建议修订意图：标题 "WorkBuddy Code CLI（`codebuddy`）安装与 ACP 启动命令探测"；交付物 "WorkBuddy Host Profile 原始脱敏记录（binary 路径/版本/`--acp` stdio 约定/退出码/fingerprint）"。
- 本轮**未**修改任务卡与 `tasks/tasks.yaml`；修订待 D2 审批后由对应任务执行。

### D-5 机 B machine_alias 仍未提供（PENDING）

- 结果：`bootstrap-assignments.yaml` 的 `assignments` 保持 `[]`，任务池为空；计划分区（A=001,003,004,005,006,008 / B=002,007）**仍未获批准**。
- 既有跨池依赖继续成立：001(A) → 002/007(B)，002/007(B) → 008(A)；分区一旦批准须保证这些跨池顺序。

## Next Steps

解锁路径严格按序，前一步未完成不得进入下一步：

1. **(a)** 维护者启用 CI 与 main 分支保护（需先 `gh auth refresh -h github.com -s workflow`）→ 完成后**重新审计 Git Hosting**，再评估 `collaboration_enabled`。
2. **(b)** 维护者提供机 B 的 `machine_alias` → 才可写入任务池（含池互斥与 D-5 的跨池依赖）。
3. **(c)** 对 TASK-I0.1-003 做 D2 卡修订，目标 host 改为 WorkBuddy Code CLI（见 D-4）。
4. **(d)** 补齐 Planner 评审指出的 I0.1 DoR 缺口。
5. **(e)** 以上全部完成后，才可开 I0.1-001（置 `status: ready`、`active_iteration: I0.1`），并开 `iterations/I0.1-orchestration-session.md`。

并行技术债（不构成解锁前置，未授权本轮处理）：`contracts/schema.sql:8` schema_version → 1.4.0；`test_doc_encoding.py` 跳过 gitignore 产物。

## Findings 与待决门禁

> 2026-12-05 修正轮：上一会话为了让临时 task_pool 通过而放宽了两条基线测试（`tests/test_agent_orchestration_contracts.py`、`tests/test_bootstrap_assignments.py`）。该测试契约变更由"自己的变更需要它"的 Agent 做出，削弱了真实门禁（任务池在 Kickoff/DoR 批准前必须为空）。本轮已**回退测试变更并清空任务池**，证据如下。

### F-01（BLOCKER，需 D2）：local-worker.yaml 门禁自相矛盾

- 事实：`docs/tests/test_project_launch_gates.py:15` 断言 `assert not (ROOT / ".maestro/local-worker.yaml").exists()`，即要求该文件**不存在**。
- 冲突：`docs/START_AGENT_1_FIRST_AGENT.md:13`、`:19`（§1 / §2.1）与 `docs/AGENT_EXECUTION_GUIDE.md:25`（§1.1）要求 Orchestrator 在**工作机上创建** `.maestro/local-worker.yaml` 并写入 7 项 runtime capability；`docs/.gitignore:2` 也把它声明为机器本地文件（忽略、不追踪）。
- 后果：任何已按 Guide 完成初始化的**工作树**都必然让该套件变红；该断言只有在"从未初始化的空仓库"里才能绿。两者对同一工作树互斥，本套件在本地永不可能为绿。
- 实测证据：本 worktree 存在（被 gitignore、未被 `git ls-files` 追踪）→ 退出码 1；临时移开该文件 → 退出码 0（见下方测试表）。
- 建议修复（需 D2 审批，涉及测试契约）：把断言改为"该文件被 gitignore **且**未被跟踪"（`git check-ignore` / `git ls-files`），而不是"不存在"。

### F-02（MAJOR）：doc encoding 测试未跳过 gitignored 产物

- 事实：`docs/tests/test_doc_encoding.py:4-7` 用 `ROOT.rglob('*')` 遍历全部文件，未按 `.gitignore` 跳过，仅排除 `.git`。
- 后果：macOS 上 `.DS_Store`（非 UTF-8）一旦出现即让套件 FAIL，与本项目内容无关。
- 处置：Orchestrator 已从 controller 工作树删除两处未跟踪的 `.DS_Store`，本套件现 PASS（297 files）。
- 建议：测试应跳过 gitignored 路径，让门禁稳定、可复现。

### F-03（INFO）：临时任务池已回退

- `docs/.maestro/bootstrap-assignments.yaml:2` 现为 `assignments: []`。任务池只应在 I0.1 DoR 批准后写入，并与机 B 全局互斥；未获批准的"计划分区"仅作为注释保留，不构成授权。

### F-04（MAJOR，需 D2）：DOC-045 仓库相对路径缺少 `docs/` 前缀

- 事实：整个文档包位于 `docs/`，但 `docs/.maestro/collaboration.yaml:29` 写 `task_state_path: tasks/tasks.yaml`，真实路径却是 `docs/tasks/tasks.yaml`。
- 断言该无前缀值的测试：`docs/tests/test_main_branch_claim_protocol.py:11`、`docs/tests/test_bootstrap_assignments.py:10`、`docs/tests/test_hosting_profile.py:10`（注：`docs/tests/test_git_collaboration_contract.py` 本身不含此断言，仅在 `:16` 以 `ROOT/'tasks/tasks.yaml'` 读取，隐含 ROOT=`docs/`）。
- 影响：启用 claim CAS 前必须解决——要么把协议路径改为"含前缀的仓库相对路径"，要么正式声明文档化项目根为 `docs/`。

### F-05（INFO）：schema.sql 版本漂移

- `docs/contracts/schema.sql:8` 仍声明 `schema_version '1.3.0'`，而 `docs/MANIFEST.md` 声明 1.4.0。属契约产物，**本轮刻意未改**，需独立的契约变更任务处理。

## 测试结果（2026-12-05，修正后；cwd=`docs/`，worktree `/tmp/maestro-bootstrap`）

| # | Suite | Exit | Verdict |
|---|---|---|---|
| 1 | `python3 tests/test_task_readiness.py` | 0 | PASS |
| 2 | `python3 tests/test_document_contracts.py` | 0 | PASS |
| 3 | `python3 tests/test_doc_encoding.py` | 0 | PASS（297 files，无 `.DS_Store`） |
| 4 | `python3 tests/test_i2_contracts.py` | 0 | PASS |
| 5 | `python3 tests/test_project_launch_gates.py` | 1 | **FAIL**（F-01：`local-worker.yaml` 存在，见下行对照） |
| 5b | 同上，临时移开 `local-worker.yaml` | 0 | PASS（对照证据，文件已即时还原） |
| 6 | `python3 tests/test_agent_orchestration_contracts.py` | 0 | PASS（测试已回退基线，`assignments==[]`） |
| 7 | `python3 tests/test_bootstrap_assignments.py` | 0 | PASS（测试已回退基线） |
| 8 | `python3 tests/test_schema_invariants.py` | 0 | PASS |
| 9 | `python3 tests/test_client_validation_contracts.py` | 0 | PASS |
| 10 | `python3 tests/test_git_collaboration_contract.py` | 0 | PASS |
| 11 | `python3 tests/test_main_branch_claim_protocol.py` | 0 | PASS |
| 12 | `python3 tests/test_hosting_profile.py` | 0 | PASS |
| 13 | `python3 tests/test_i0_1_evidence.py` | 1 | **FAIL（预期）**：I0.1 证据尚未产出 |

## 测试结果（Steward 会话三，追加 D-1～D-5 后复测；cwd=`docs/`，worktree `/tmp/maestro-bootstrap`）

本轮仅改 `iterations/PROJECT_BOOTSTRAP-ledger.md`、`.maestro/project-bootstrap.yaml`（notes 追加 3 条）、`.maestro/collaboration.yaml`（仅注释），未触碰 `tasks/tasks.yaml`、任务卡、测试与契约。

| # | Suite | Exit | Verdict |
|---|---|---|---|
| 1 | `python3 tests/test_task_readiness.py` | 0 | PASS |
| 2 | `python3 tests/test_document_contracts.py` | 0 | PASS |
| 3 | `python3 tests/test_doc_encoding.py` | 0 | PASS |
| 4 | `python3 tests/test_i2_contracts.py` | 0 | PASS |
| 5 | `python3 tests/test_agent_orchestration_contracts.py` | 0 | PASS |
| 6 | `python3 tests/test_bootstrap_assignments.py` | 0 | PASS（`assignments==[]`） |
| 7 | `python3 tests/test_schema_invariants.py` | 0 | PASS |
| 8 | `python3 tests/test_client_validation_contracts.py` | 0 | PASS |
| 9 | `python3 tests/test_git_collaboration_contract.py` | 0 | PASS |
| 10 | `python3 tests/test_main_branch_claim_protocol.py` | 0 | PASS |
| 11 | `python3 tests/test_hosting_profile.py` | 0 | PASS（`hosting_profile: null`，未启用） |
| 12 | `python3 tests/test_project_launch_gates.py`（`.maestro/local-worker.yaml` 在场） | 1 | **FAIL**（F-01，预期且非本轮引入） |
| 13 | 同上，临时移开 `local-worker.yaml` | 0 | PASS（对照；文件已即时还原，`cmp` 校验一致） |
| 14 | 两个已改 YAML 的 jsonschema 校验（`project-bootstrap`、`collaboration`） | 0 | PASS |

## Decisions / Approvals

| Decision ID | Level | Recommendation | Approval State | Affected Tasks |
|---|---|---|---|---|
| M-3 | 维护者 | main 保护 0 approvals + enforce_admins | DEFERRED（D-3，2026-12-05） | 全部 |
| M-4 | 维护者 | 提供机 B machine_alias | PENDING（D-5，2026-12-05） | TASK-I0.1-002/007 领取前置 |
| D2-I0.1-003 | D2（任务卡修订） | 目标 host 由 DSH 改为 WorkBuddy Code CLI（D-4） | PENDING（维护者） | TASK-I0.1-003 |
| D2 | D2（协议/测试契约） | 将 `cas_verified` 强制条件限定为 `main_branch_fast_forward_cas` | PENDING（维护者） | TASK-I1.9-003/004/007 |

## Iteration Exit Evidence

- [ ] All required parent tasks merged
- [ ] Required CR/QA/E2E reports attached
- [ ] Merge commits verified on default branch
- [ ] Feature branches cleaned or cleanup_pending explicitly listed
- [ ] Risks and ADRs updated
- [ ] Iteration Exit Criteria verified
